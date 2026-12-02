mod config;
mod posts;

use std::{env, fs, net::SocketAddr, time::UNIX_EPOCH};

use axum::{Router, extract::Path, http::StatusCode, http::Uri, routing::get};
use config::Config;
use maud::{DOCTYPE, Markup, PreEscaped, html};
use posts::{Post, PostMeta};
use tower_http::{services::ServeDir, trace::TraceLayer};
use tracing::info;

const BOOKLET: &str =
    "https://cdn.jsdelivr.net/npm/remixicon@4.9.1/icons/Document/booklet-fill.svg";
const SUITCASE: &str = "https://cdn.jsdelivr.net/npm/remixicon@4.9.1/icons/Map/suitcase-fill.svg";
const MOON: &str = "https://cdn.jsdelivr.net/npm/remixicon@4.9.1/icons/Weather/moon-fill.svg";
const SUN: &str = "https://cdn.jsdelivr.net/npm/remixicon@4.9.1/icons/Weather/sun-fill.svg";

struct OpenGraph {
    title: String,
    description: String,
    url: String,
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
        .fallback(not_found)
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
    config: &Config,
    content: Markup,
    title: &str,
    current: &str,
    og: Option<&OpenGraph>,
) -> Markup {
    html! {
        (DOCTYPE)
        html {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                meta name="theme-color" content="#006D5B";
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

                script { (PreEscaped(r#"(function(){var t;try{t=localStorage.getItem("theme")}catch(e){}if(t!=="light"&&t!=="dark"){t=matchMedia("(prefers-color-scheme: dark)").matches?"dark":"light"}document.documentElement.setAttribute("data-theme",t)})()"#)) }
                link rel="preconnect" href="https://fonts.googleapis.com";
                link rel="preconnect" href="https://fonts.gstatic.com" crossorigin;
                link rel="icon" type="image/svg+xml" href="/static/icon.svg";
                link href="https://fonts.googleapis.com/css2?family=Roboto:wght@400;500;700&family=Roboto+Mono:wght@400;500&display=swap" rel="stylesheet";
                link href=(format!("/static/style.css?v={}", asset_version("static/style.css"))) rel="stylesheet";
            }
            body {
                (header(config, current))
                main {
                    (content)
                }
                (footer(config))
                script { (PreEscaped(r#"(function(){var b=document.getElementById("theme-toggle"),m=matchMedia("(prefers-color-scheme: dark)");function g(){try{return localStorage.getItem("theme")}catch(e){return null}}function s(t){document.documentElement.setAttribute("data-theme",t);b.setAttribute("aria-pressed",t==="dark")}b.hidden=false;s(document.documentElement.getAttribute("data-theme"));b.addEventListener("click",function(){var t=document.documentElement.getAttribute("data-theme")==="dark"?"light":"dark";s(t);try{localStorage.setItem("theme",t)}catch(e){}});m.addEventListener("change",function(e){var t=g();if(t!=="light"&&t!=="dark"){s(e.matches?"dark":"light")}})})()"#)) }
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

async fn index() -> Markup {
    let config = config::current();
    let page = &config.pages.index;
    let contacts = &config.contacts;
    let links = &config.links;
    let has_contacts = !contacts.text.is_empty() || !contacts.items.is_empty();
    let has_links = !links.text.is_empty() || !links.items.is_empty();

    layout(
        &config,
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
        None,
    )
}

async fn blog() -> Markup {
    let config = config::current();
    let list = posts::list(&config);
    layout(
        &config,
        blog_page(&config, &list),
        &config.pages.blog.heading,
        "/blog",
        None,
    )
}

async fn post(Path(slug): Path<String>) -> Result<Markup, (StatusCode, Markup)> {
    let config = config::current();
    match posts::load(&config, &slug) {
        Some(post) => {
            let (content, og) = post_page(&config, &post);
            Ok(layout(&config, content, &post.title, "/blog", Some(&og)))
        }
        None => Err(not_found_response(&config, &format!("/blog/{slug}"))),
    }
}

async fn not_found(uri: Uri) -> (StatusCode, Markup) {
    let config = config::current();
    not_found_response(&config, uri.path())
}

fn not_found_response(config: &Config, path: &str) -> (StatusCode, Markup) {
    (
        StatusCode::NOT_FOUND,
        layout(
            config,
            not_found_page(config, path),
            &config.pages.not_found.title,
            "",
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

async fn projects() -> Markup {
    let config = config::current();
    let page = &config.pages.projects;
    layout(
        &config,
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

fn page_card(name: &str, page: &str, img: &str) -> Markup {
    html! {
        a.page_card href=(page) {
            img src=(img) alt="";
            h2 { (name) }
        }
    }
}

fn header(config: &Config, current: &str) -> Markup {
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
                @for (label, path) in nav {
                    a class=(if current == path { "selected" } else { "" }) href=(path) { (label) }
                }
                button.theme-toggle id="theme-toggle" type="button" hidden aria-label=(config.site.theme_toggle) {
                    img.moon src=(MOON) alt="";
                    img.sun src=(SUN) alt="";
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
