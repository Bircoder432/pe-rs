use std::{
    fs,
    sync::{Arc, LazyLock, RwLock},
    time::SystemTime,
};

use serde::Deserialize;
use tracing::{info, warn};

const PATH: &str = "config.toml";

static CONFIG: LazyLock<RwLock<State>> = LazyLock::new(|| {
    let (config, stamp) = read().unwrap_or_else(|e| panic!("{e}"));
    info!("config loaded");
    RwLock::new(State {
        config: Arc::new(config),
        stamp,
    })
});

struct State {
    config: Arc<Config>,
    stamp: Stamp,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    modified: SystemTime,
    len: u64,
}

pub fn current() -> Arc<Config> {
    let stamp = stamp();
    if let Ok(state) = CONFIG.read()
        && stamp == Some(state.stamp)
    {
        return state.config.clone();
    }

    match read() {
        Ok((config, stamp)) => {
            let mut state = CONFIG.write().unwrap();
            state.config = Arc::new(config);
            state.stamp = stamp;
            info!("config reloaded");
            state.config.clone()
        }
        Err(error) => {
            warn!(%error, "config reload failed, keeping previous");
            CONFIG.read().unwrap().config.clone()
        }
    }
}

fn stamp() -> Option<Stamp> {
    let meta = fs::metadata(PATH).ok()?;
    Some(Stamp {
        modified: meta.modified().ok()?,
        len: meta.len(),
    })
}

fn read() -> Result<(Config, Stamp), String> {
    let meta = fs::metadata(PATH).map_err(|e| format!("{PATH}: {e}"))?;
    let stamp = Stamp {
        modified: meta.modified().map_err(|e| format!("{PATH}: {e}"))?,
        len: meta.len(),
    };
    let text = fs::read_to_string(PATH).map_err(|e| format!("{PATH}: {e}"))?;
    let config = toml::from_str(&text).map_err(|e| format!("{PATH}: {e}"))?;
    Ok((config, stamp))
}

#[derive(Deserialize)]
pub struct Config {
    pub site: Site,
    #[serde(default)]
    pub theme: Theme,
    pub pages: Pages,
    pub post: PostTexts,
    pub contacts: Contacts,
    pub links: Links,
    #[serde(default)]
    pub projects: Vec<Project>,
}

#[derive(Deserialize)]
pub struct Site {
    pub brand: String,
    pub footer: String,
    pub wallpaper_picker: String,
    pub base_url: String,
}

#[derive(Deserialize)]
pub struct Theme {
    #[serde(default = "default_scheme")]
    pub scheme: String,
    #[serde(default = "default_true")]
    pub dark: bool,
    #[serde(default)]
    pub default_wallpaper: Option<String>,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            scheme: "content".into(),
            dark: true,
            default_wallpaper: None,
        }
    }
}

fn default_scheme() -> String {
    "content".into()
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
pub struct Pages {
    pub index: Index,
    pub blog: Blog,
    pub projects: Projects,
    pub not_found: NotFound,
}

#[derive(Deserialize)]
pub struct Index {
    pub nav: String,
    pub heading: String,
    pub subtitle: String,
    pub next: String,
}

#[derive(Deserialize)]
pub struct Blog {
    pub nav: String,
    pub heading: String,
    pub subtitle: String,
    pub empty: String,
    pub back: String,
    pub created: String,
    pub modified: String,
    pub preview_length: usize,
    pub months: [String; 12],
}

#[derive(Deserialize)]
pub struct Projects {
    pub nav: String,
    pub heading: String,
    pub subtitle: String,
    pub empty: String,
}

#[derive(Deserialize)]
pub struct NotFound {
    pub title: String,
    pub code: String,
    pub heading: String,
    pub subtitle: String,
    pub request: String,
    pub method: String,
    pub status: String,
    pub status_value: String,
    pub routes: String,
    pub recent: String,
    pub home: String,
    pub blog: String,
}

#[derive(Deserialize)]
pub struct PostTexts {
    pub spoiler: String,
    pub warning: String,
    pub danger: String,
    pub code_plain: String,
}

#[derive(Deserialize)]
pub struct Contacts {
    pub heading: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub items: Vec<Item>,
}

#[derive(Deserialize)]
pub struct Links {
    pub heading: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub items: Vec<Item>,
}

#[derive(Deserialize)]
pub struct Item {
    pub label: String,
    pub url: String,
    #[serde(default)]
    pub value: Option<String>,
}

#[derive(Deserialize)]
pub struct Project {
    pub name: String,
    pub description: String,
    pub url: String,
    pub link: String,
}
