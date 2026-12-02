use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, RwLock},
    time::SystemTime,
};

use chrono::{DateTime, Datelike, Local};
use jotdown::{Attributes, Container, Event};
use maud::{Markup, PreEscaped, html};
use syntect::{
    html::{ClassStyle, ClassedHTMLGenerator},
    parsing::SyntaxSet,
    util::LinesWithEndings,
};
use tracing::info;

use crate::config::Config;

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);

pub struct PostMeta {
    pub slug: String,
    pub title: String,
    pub month: String,
    pub created: String,
    pub modified: String,
    pub preview: String,
    created_at: SystemTime,
}

pub struct Post {
    pub slug: String,
    pub title: String,
    pub created: String,
    pub modified: String,
    pub preview: String,
    pub body: Markup,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    modified: SystemTime,
}

struct PostsState {
    list: Arc<Vec<PostMeta>>,
    stamp: Option<Stamp>,
}

static POSTS: LazyLock<RwLock<PostsState>> = LazyLock::new(|| {
    let list = Arc::new(read_all());
    info!(count = list.len(), "posts loaded");
    RwLock::new(PostsState {
        list,
        stamp: dir_stamp(),
    })
});

fn dir_stamp() -> Option<Stamp> {
    let meta = fs::metadata("posts").ok()?;
    Some(Stamp {
        modified: meta.modified().ok()?,
    })
}

pub fn list(_config: &Config) -> Arc<Vec<PostMeta>> {
    let stamp = dir_stamp();
    if let Ok(state) = POSTS.read() {
        if stamp == state.stamp {
            return state.list.clone();
        }
    }

    let list = Arc::new(read_all());
    let mut state = POSTS.write().unwrap();
    state.list = list.clone();
    state.stamp = stamp;
    info!(count = list.len(), "posts reloaded");
    list
}

pub fn load(config: &Config, slug: &str) -> Option<Post> {
    let path = paths().find(|p| p.file_stem().is_some_and(|s| s.to_string_lossy() == slug))?;
    let meta = read_meta(&path, config)?;
    let body = render_file(&path, config)?;
    Some(Post {
        slug: meta.slug,
        title: meta.title,
        created: meta.created,
        modified: meta.modified,
        preview: meta.preview,
        body,
    })
}

fn read_all() -> Vec<PostMeta> {
    let config = crate::config::current();
    let mut posts: Vec<PostMeta> = paths().filter_map(|p| read_meta(&p, &config)).collect();
    posts.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    posts
}

fn paths() -> impl Iterator<Item = PathBuf> {
    fs::read_dir("posts")
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.to_string_lossy() == "djot"))
}

fn read_meta(path: &Path, config: &Config) -> Option<PostMeta> {
    let source = fs::read_to_string(path).ok()?;
    let meta = fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let created = meta.created().unwrap_or(modified);
    let slug = path.file_stem()?.to_string_lossy().into_owned();

    let mut events: VecDeque<Event> = jotdown::Parser::new(&source).collect();
    let title = take_title(&mut events).unwrap_or_else(|| humanize(&slug));
    let preview = preview(&events, config);

    Some(PostMeta {
        slug,
        title,
        month: month(created, config),
        created: date(created),
        modified: date(modified),
        preview,
        created_at: created,
    })
}

fn render_file(path: &Path, config: &Config) -> Option<Markup> {
    let source = fs::read_to_string(path).ok()?;
    let events: VecDeque<Event> = jotdown::Parser::new(&source).collect();
    Some(render(events, config))
}

fn date(time: SystemTime) -> String {
    DateTime::<Local>::from(time).format("%d.%m.%Y").to_string()
}

fn month(time: SystemTime, config: &Config) -> String {
    let date = DateTime::<Local>::from(time);
    format!(
        "{} {}",
        config.pages.blog.months[date.month0() as usize],
        date.year()
    )
}

fn humanize(slug: &str) -> String {
    let text = slug.replace(['-', '_'], " ");
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => text,
    }
}

fn text_of(event: &Event, out: &mut String) {
    match event {
        Event::Str(s) | Event::Symbol(s) => out.push_str(s),
        Event::Softbreak | Event::Hardbreak | Event::NonBreakingSpace => out.push(' '),
        Event::Ellipsis => out.push('…'),
        Event::EnDash => out.push('–'),
        Event::EmDash => out.push('—'),
        Event::LeftDoubleQuote => out.push('“'),
        Event::RightDoubleQuote => out.push('”'),
        Event::LeftSingleQuote => out.push('‘'),
        Event::RightSingleQuote => out.push('’'),
        _ => {}
    }
}

fn take_title(events: &mut VecDeque<Event>) -> Option<String> {
    let start = events
        .iter()
        .position(|e| matches!(e, Event::Start(Container::Heading { level: 1, .. }, _)))?;
    let mut end = start;
    while end < events.len() && !matches!(events[end], Event::End(Container::Heading { .. })) {
        end += 1;
    }
    let mut title = String::new();
    for event in events.drain(start..=end.min(events.len() - 1)) {
        text_of(&event, &mut title);
    }
    Some(title).filter(|t| !t.is_empty())
}

fn preview(events: &VecDeque<Event>, config: &Config) -> String {
    let mut text = String::new();
    let mut inside = false;
    for event in events {
        match event {
            Event::Start(Container::Paragraph, _) => inside = true,
            Event::End(Container::Paragraph) if inside => break,
            _ if inside => text_of(event, &mut text),
            _ => {}
        }
    }
    let limit = config.pages.blog.preview_length;
    if text.chars().count() <= limit {
        return text;
    }
    let cut: String = text.chars().take(limit).collect();
    let trimmed = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head);
    format!("{trimmed}…")
}

fn render(events: VecDeque<Event>, config: &Config) -> Markup {
    PreEscaped(jotdown::html::render_to_string(
        transform(events, config).into_iter(),
    ))
}

fn render_inner(events: VecDeque<Event>) -> String {
    let stream = std::iter::once(Event::Start(Container::Document, Attributes::new()))
        .chain(events)
        .chain(std::iter::once(Event::End(Container::Document)));
    jotdown::html::render_to_string(stream)
}

fn transform<'s>(mut events: VecDeque<Event<'s>>, config: &Config) -> VecDeque<Event<'s>> {
    let mut out = VecDeque::new();

    while let Some(event) = events.pop_front() {
        match event {
            Event::Start(Container::CodeBlock { language }, _) => {
                let mut code = String::new();
                while let Some(inner) = events.pop_front() {
                    match inner {
                        Event::End(Container::CodeBlock { .. }) => break,
                        Event::Str(s) => code.push_str(&s),
                        Event::Softbreak | Event::Hardbreak => code.push('\n'),
                        _ => {}
                    }
                }
                out.extend(raw_block(code_markup(&code, language.as_ref(), config)));
            }
            Event::Start(Container::Div { class }, _) if class.as_ref() == "spoiler" => {
                let inner = transform(take_div(&mut events), config);
                out.extend(raw_block(spoiler_markup(render_inner(inner), config)));
            }
            Event::Start(Container::Div { class }, attrs)
                if matches!(class.as_ref(), "warning" | "danger") =>
            {
                let title = if class.as_ref() == "warning" {
                    config.post.warning.as_str()
                } else {
                    config.post.danger.as_str()
                };
                out.push_back(Event::Start(Container::Div { class }, attrs));
                out.extend(raw_block(title_markup(title)));
            }
            other => out.push_back(other),
        }
    }

    out
}

fn take_div<'s>(events: &mut VecDeque<Event<'s>>) -> VecDeque<Event<'s>> {
    let mut inner = VecDeque::new();
    let mut depth = 1;
    while let Some(event) = events.pop_front() {
        match &event {
            Event::Start(Container::Div { .. }, _) => depth += 1,
            Event::End(Container::Div { .. }) => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
        inner.push_back(event);
    }
    inner
}

fn raw_block<'s>(markup: String) -> [Event<'s>; 3] {
    [
        Event::Start(
            Container::RawBlock {
                format: "html".into(),
            },
            Attributes::new(),
        ),
        Event::Str(markup.into()),
        Event::End(Container::RawBlock {
            format: "html".into(),
        }),
    ]
}

fn code_markup(code: &str, language: &str, config: &Config) -> String {
    let label = if language.is_empty() {
        config.post.code_plain.as_str()
    } else {
        language
    };
    html! {
        div.code {
            span.code-lang { (label) }
            pre {
                code { (PreEscaped(highlight(code, language))) }
            }
        }
    }
    .into_string()
}

fn spoiler_markup(inner: String, config: &Config) -> String {
    html! {
        details.spoiler {
            summary { (config.post.spoiler) }
            div.spoiler-body { (PreEscaped(inner)) }
        }
    }
    .into_string()
}

fn title_markup(title: &str) -> String {
    html! {
        p.adm-title { (title) }
    }
    .into_string()
}

fn highlight(code: &str, language: &str) -> String {
    let syntax = SYNTAXES
        .find_syntax_by_token(language)
        .unwrap_or_else(|| SYNTAXES.find_syntax_plain_text());
    let mut generator = ClassedHTMLGenerator::new_with_class_style(
        syntax,
        &SYNTAXES,
        ClassStyle::SpacedPrefixed { prefix: "hl-" },
    );
    for line in LinesWithEndings::from(code) {
        if generator
            .parse_html_for_line_which_includes_newline(line)
            .is_err()
        {
            break;
        }
    }
    generator.finalize()
}
