mod config;
mod palette;
mod posts;

use std::{convert::Infallible, env, fs, net::SocketAddr, sync::Arc, time::UNIX_EPOCH};

use axum::{
    Router,
    extract::{FromRequestParts, Path, Request},
    http::{
        HeaderValue, StatusCode, Uri,
        header::{COOKIE, SET_COOKIE},
        request::Parts,
    },
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use config::Config;
use maud::{DOCTYPE, Markup, PreEscaped, html};
use posts::{Post, PostMeta};
use tower_http::{services::ServeDir, trace::TraceLayer};
use tracing::info;

const BOOKLET: &str =
    "https://cdn.jsdelivr.net/npm/remixicon@4.9.1/icons/Document/booklet-fill.svg";
const SUITCASE: &str = "https://cdn.jsdelivr.net/npm/remixicon@4.9.1/icons/Map/suitcase-fill.svg";
const PICKER_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect width="18" height="18" x="3" y="3" rx="2" ry="2"/><circle cx="9" cy="9" r="2"/><path d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21"/></svg>"#;

const WALL_COOKIE: &str = "wall";

struct OpenGraph {
    title: String,
    description: String,
    url: String,
}

struct Theming {
    config: Arc<Config>,
    list: Arc<Vec<palette::Wallpaper>>,
    selected: palette::Wallpaper,
}

impl<S: Send + Sync> FromRequestParts<S> for Theming {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let config = config::current();
        let list = palette::current();
        let cookie = parts
            .headers
            .get(COOKIE)
            .and_then(|v| v.to_str().ok())
            .and_then(|cookies| cookie_value(cookies, WALL_COOKIE));
        let selected = palette::pick(list.as_ref(), cookie.as_deref(), &config.theme);
        Ok(Self {
            config,
            list,
            selected,
        })
    }
}

async fn wall_cookie_mw(req: Request, next: Next) -> Response {
    if let Some(file) = query_param(req.uri().query(), WALL_COOKIE)
        && !file.is_empty()
        && palette::current().iter().any(|w| w.file == file)
    {
        let mut res = Redirect::to(req.uri().path()).into_response();
        if let Ok(value) = HeaderValue::from_str(&format!(
            "{WALL_COOKIE}={file}; Path=/; Max-Age=31536000; SameSite=Lax"
        )) {
            res.headers_mut().append(SET_COOKIE, value);
        }
        return res;
    }
    next.run(req).await
}

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("RUST_LOG")
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let addr: SocketAddr = parse_listen_addr();
    info!(%addr, "listening");

    let app = Router::new()
        .route("/", get(index))
        .route("/blog", get(blog))
        .route("/blog/{slug}", get(post))
        .route("/projects", get(projects))
        .nest_service("/static", ServeDir::new("static"))
        .nest_service("/wallpapers", ServeDir::new("wallpapers"))
        .fallback(not_found)
        .layer(middleware::from_fn(wall_cookie_mw))
        .layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

fn parse_listen_addr() -> SocketAddr {
    let host = env::var("LISTEN_ADDR").unwrap_or_else(|_| "127.0.0.1".into());
    let port: u16 = env::var("LISTEN_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(6769);
    format!("{host}:{port}")
        .parse()
        .expect("неверный LISTEN_ADDR/LISTEN_PORT")
}

fn layout(
    theming: &Theming,
    content: Markup,
    title: &str,
    current: &str,
    path: &str,
    og: Option<&OpenGraph>,
) -> Markup {
    let config = &theming.config;
    html! {
        (DOCTYPE)
        html {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                meta name="theme-color" content=(theming.selected.accent);
                title { (title) " | " (config.site.brand) }

                @if let Some(og) = og {
                    meta property="og:title" content=(og.title);
                    meta property="og:description" content=(og.description);
                    meta property="og:url" content=(og.url);
                    meta property="og:type" content="article";
                    meta name="twitter:card" content="summary_large_image";
                    meta name="twitter:title" content=(og.title);
                    meta name="twitter:description" content=(og.description);
                }

                link rel="preconnect" href="https://fonts.googleapis.com";
                link rel="preconnect" href="https://fonts.gstatic.com" crossorigin;
                link rel="icon" type="image/svg+xml" href="/static/icon.svg";
                link href="https://fonts.googleapis.com/css2?family=Roboto:wght@400;500;700&family=Roboto+Mono:wght@400;500&display=swap" rel="stylesheet";
                link href=(format!("/static/style.css?v={}", asset_version("static/style.css"))) rel="stylesheet";
                style { (PreEscaped(&theming.selected.css)) }
            }
            body {
                (header(theming, current, path))
                main {
                    (content)
                }
                (footer(config))
            }
        }
    }
}

fn asset_version(path: &str) -> u64 {
    fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

async fn index(theming: Theming) -> Markup {
    let config = &theming.config;
    let page = &config.pages.index;
    let contacts = &config.contacts;
    let links = &config.links;
    let has_contacts = !contacts.text.is_empty() || !contacts.items.is_empty();
    let has_links = !links.text.is_empty() || !links.items.is_empty();

    layout(
        &theming,
        html! {
            h1 { (page.heading) }
            h3 { (page.subtitle) }

            h2 { (page.next) }
            section.pages {
                (page_card(&config.pages.blog.nav, "/blog", BOOKLET))
                (page_card(&config.pages.projects.nav, "/projects", SUITCASE))
            }

            @if has_contacts || has_links {
                div.index-extra {
                    @if has_contacts {
                        section.contacts {
                            h2 { (contacts.heading) }
                            @if !contacts.text.is_empty() {
                                p { (contacts.text) }
                            }
                            @if !contacts.items.is_empty() {
                                ul.contact-list {
                                    @for item in &contacts.items {
                                        li {
                                            span.contact-label { (item.label) }
                                            (ext_link(&item.url, item.value.as_deref().unwrap_or(&item.label)))
                                        }
                                    }
                                }
                            }
                        }
                    }
                    @if has_links {
                        section.links {
                            h2 { (links.heading) }
                            @if !links.text.is_empty() {
                                p { (links.text) }
                            }
                            @if !links.items.is_empty() {
                                ul.link-list {
                                    @for item in &links.items {
                                        li { (ext_link(&item.url, &item.label)) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        },
        &page.nav,
        "/",
        "/",
        None,
    )
}

async fn blog(theming: Theming) -> Markup {
    let config = &theming.config;
    let list = posts::list(config);
    layout(
        &theming,
        blog_page(config, &list),
        &config.pages.blog.heading,
        "/blog",
        "/blog",
        None,
    )
}

async fn post(theming: Theming, Path(slug): Path<String>) -> Result<Markup, (StatusCode, Markup)> {
    let config = &theming.config;
    match posts::load(config, &slug) {
        Some(post) => {
            let (content, og) = post_page(config, &post);
            Ok(layout(
                &theming,
                content,
                &post.title,
                "/blog",
                &format!("/blog/{slug}"),
                Some(&og),
            ))
        }
        None => Err(not_found_response(&theming, &format!("/blog/{slug}"))),
    }
}

async fn not_found(theming: Theming, uri: Uri) -> (StatusCode, Markup) {
    not_found_response(&theming, uri.path())
}

fn not_found_response(theming: &Theming, path: &str) -> (StatusCode, Markup) {
    (
        StatusCode::NOT_FOUND,
        layout(
            theming,
            not_found_page(&theming.config, path),
            &theming.config.pages.not_found.title,
            "",
            path,
            None,
        ),
    )
}

fn not_found_page(config: &Config, path: &str) -> Markup {
    let page = &config.pages.not_found;
    let routes = [
        ("/", config.pages.index.nav.as_str()),
        ("/blog", config.pages.blog.nav.as_str()),
        ("/projects", config.pages.projects.nav.as_str()),
    ];
    let recent = posts::list(config);

    html! {
        section.nf-hero {
            div.nf-code { (page.code) }
            div.nf-intro {
                h1 { (page.heading) }
                h3 { (page.subtitle) }
                div.nf-actions {
                    a.nf-primary href="/" { (page.home) }
                    a.nf-ghost href="/blog" { (page.blog) }
                }
            }
        }

        dl.nf-meta {
            div {
                dt { (page.request) }
                dd.nf-path { (path) }
            }
            div {
                dt { (page.method) }
                dd { "GET" }
            }
            div {
                dt { (page.status) }
                dd { (page.status_value) }
            }
        }

        div.nf-grid {
            section {
                h2 { (page.routes) }
                ul.nf-routes {
                    @for (route, name) in routes {
                        li {
                            a href=(route) {
                                span.nf-method { "GET" }
                                span.nf-route-path { (route) }
                                span.nf-route-name { (name) }
                            }
                        }
                    }
                }
            }
            @if !recent.is_empty() {
                section {
                    h2 { (page.recent) }
                    ul.nf-recent {
                        @for post in recent.iter().take(3) {
                            li {
                                a href=(format!("/blog/{}", post.slug)) { (post.title) }
                                span { (post.created) }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn grouped<'a>(list: &'a [PostMeta]) -> Vec<(&'a str, Vec<&'a PostMeta>)> {
    let mut groups: Vec<(&'a str, Vec<&'a PostMeta>)> = Vec::new();
    for post in list.iter() {
        match groups.last_mut() {
            Some((month, posts)) if *month == post.month => posts.push(post),
            _ => groups.push((&post.month, vec![post])),
        }
    }
    groups
}

fn blog_page(config: &Config, list: &[PostMeta]) -> Markup {
    let page = &config.pages.blog;
    html! {
        h1 { (page.heading) }
        h3 { (page.subtitle) }

        @if list.is_empty() {
            p.empty { (page.empty) }
        } @else {
            @for (month, posts) in grouped(list) {
                section.archive-month {
                    h2 { (month) }
                    ul.archive-list {
                        @for post in posts {
                            li {
                                a.archive-title href=(format!("/blog/{}", post.slug)) { (post.title) }
                                p.archive-preview { (post.preview) }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn post_page(config: &Config, post: &Post) -> (Markup, OpenGraph) {
    let page = &config.pages.blog;
    let og = OpenGraph {
        title: post.title.clone(),
        description: post.preview.clone(),
        url: format!("{}/blog/{}", config.site.base_url, post.slug),
    };
    let content = html! {
        a.back href="/blog" { (page.back) }
        article.post {
            h1.post-title { (post.title) }
            p.post-date {
                (page.created) " " (post.created)
                @if post.modified != post.created {
                    " · " (page.modified) " " (post.modified)
                }
            }
            div.post-body { (post.body) }
        }
        script { (PreEscaped(r#"window.MathJax={tex:{inlineMath:[["\\(","\\)"]],displayMath:[["\\[","\\]"]],processEscapes:true},options:{skipHtmlTags:["script","noscript","style","textarea","pre","code"]}};"#)) }
        script defer src="https://cdn.jsdelivr.net/npm/mathjax@3/es5/tex-chtml.js" {}
    };
    (content, og)
}

async fn projects(theming: Theming) -> Markup {
    let config = &theming.config;
    let page = &config.pages.projects;
    layout(
        &theming,
        html! {
            h1 { (page.heading) }
            h3 { (page.subtitle) }

            @if config.projects.is_empty() {
                p.empty { (page.empty) }
            } @else {
                div.list {
                    @for project in &config.projects {
                        article.card {
                            h2 { (project.name) }
                            p { (project.description) }
                            @if project.url.starts_with("http") {
                                a.link href=(project.url) target="_blank" rel="noopener" { (project.link) }
                            } @else {
                                a.link href=(project.url) { (project.link) }
                            }
                        }
                    }
                }
            }
        },
        &page.heading,
        "/projects",
        "/projects",
        None,
    )
}

fn ext_link(url: &str, text: &str) -> Markup {
    html! {
        @if url.starts_with("http") {
            a href=(url) target="_blank" rel="noopener" { (text) }
        } @else {
            a href=(url) { (text) }
        }
    }
}

fn page_card(name: &str, page: &str, icon: &str) -> Markup {
    html! {
        a.page_card href=(page) {
            span.page-icon style=(format!("--icon:url('{icon}')")) {}
            h2 { (name) }
        }
    }
}

fn header(theming: &Theming, current: &str, path: &str) -> Markup {
    let config = &theming.config;
    let pages = &config.pages;
    let nav = [
        (pages.index.nav.as_str(), "/"),
        (pages.blog.nav.as_str(), "/blog"),
        (pages.projects.nav.as_str(), "/projects"),
    ];
    html! {
        header {
            a href="/" { (config.site.brand) }
            nav {
                @for (label, href) in nav {
                    a class=(if current == href { "selected" } else { "" }) href=(href) { (label) }
                }
                (wallpaper_picker(theming, path))
            }
        }
    }
}

fn wallpaper_picker(theming: &Theming, path: &str) -> Markup {
    let config = &theming.config;
    if theming.list.is_empty() {
        return html! {};
    }
    let picker_path = if path.starts_with('/') {
        path.to_string()
    } else {
        "/".to_string()
    };
    html! {
        details.wall-picker {
            summary title=(config.site.wallpaper_picker) aria-label=(config.site.wallpaper_picker) {
                (PreEscaped(PICKER_ICON))
            }
            div.wall-menu {
                p.wall-title { (config.site.wallpaper_picker) }
                div.wall-grid {
                    @for w in theming.list.iter() {
                        a class=(if w.file == theming.selected.file { "wall-item selected" } else { "wall-item" })
                            href=(format!("{}?wall={}", picker_path, urlencode(&w.file)))
                            title=(w.file)
                        {
                            img src=(w.url) alt="" loading="lazy";
                            span.wall-name { (w.name) }
                        }
                    }
                }
            }
        }
    }
}

fn footer(config: &Config) -> Markup {
    html! {
        footer { p { (config.site.footer) } }
    }
}

fn cookie_value(cookies: &str, name: &str) -> Option<String> {
    cookies.split(';').find_map(|pair| {
        let (key, value) = pair.trim().split_once('=')?;
        (key == name).then(|| value.to_string())
    })
}

fn query_param(query: Option<&str>, name: &str) -> Option<String> {
    for pair in query?.split('&') {
        if let Some((key, value)) = pair.split_once('=')
            && key == name
        {
            return Some(percent_decode(value));
        }
    }
    None
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = |digit: u8| (digit as char).to_digit(16).unwrap_or(0) as u8;
                out.push((hex(bytes[i + 1]) << 4) | hex(bytes[i + 2]));
                i += 3;
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn urlencode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}
