use std::{
    fs,
    path::Path,
    sync::{Arc, LazyLock, RwLock},
    time::SystemTime,
};

use material_color_utilities_rust::{
    Argb, DynamicScheme, Hct, QuantizerResult, ScoreOptions, argb_from_rgb, hex_from_argb,
    quantize_celebi, ranked_suggestions, rgba_from_argb,
};
use tracing::{info, warn};

use crate::config;

const DIR: &str = "wallpapers";
const EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];
const THUMBNAIL: u32 = 256;
const QUANTIZE_COLORS: u16 = 128;
const FALLBACK_SOURCE: Argb = 0xff00_6d5b;

#[derive(Clone)]
pub struct Wallpaper {
    pub file: String,
    pub name: String,
    pub url: String,
    pub accent: String,
    pub css: String,
}

#[derive(Clone, Copy, PartialEq)]
struct DirStamp {
    modified: Option<SystemTime>,
    len: usize,
}

struct Cache {
    list: Arc<Vec<Wallpaper>>,
    stamp: DirStamp,
    dark: bool,
    variant: String,
}

static WALLS: LazyLock<RwLock<Cache>> = LazyLock::new(|| {
    let list = Arc::new(scan(&config::current().theme));
    let stamp = dir_stamp();
    info!(count = list.len(), "wallpaper palette computed");
    RwLock::new(Cache {
        list,
        stamp,
        dark: config::current().theme.dark,
        variant: config::current().theme.scheme.clone(),
    })
});

pub fn current() -> Arc<Vec<Wallpaper>> {
    let stamp = dir_stamp();
    let theme = &config::current().theme;
    if let Ok(cache) = WALLS.read()
        && cache.stamp == stamp
        && cache.dark == theme.dark
        && cache.variant == theme.scheme
    {
        return cache.list.clone();
    }

    let list = Arc::new(scan(theme));
    info!(count = list.len(), "wallpaper palette recomputed");
    if let Ok(mut cache) = WALLS.write() {
        cache.list = list.clone();
        cache.stamp = stamp;
        cache.dark = theme.dark;
        cache.variant = theme.scheme.clone();
    }
    list
}

pub fn find<'a>(list: &'a [Wallpaper], file: &str) -> Option<&'a Wallpaper> {
    list.iter().find(|w| w.file == file)
}

pub fn pick(list: &[Wallpaper], cookie: Option<&str>, theme: &config::Theme) -> Wallpaper {
    let found = cookie
        .and_then(|file| find(list, file))
        .or_else(|| {
            theme
                .default_wallpaper
                .as_deref()
                .filter(|d| !d.is_empty())
                .and_then(|d| find(list, d))
        })
        .or_else(|| list.first());
    match found {
        Some(w) => w.clone(),
        None => fallback(theme),
    }
}

fn dir_stamp() -> DirStamp {
    let modified = fs::metadata(DIR).ok().and_then(|m| m.modified().ok());
    let len = fs::read_dir(DIR)
        .map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .filter(|e| {
                    e.file_name()
                        .to_string_lossy()
                        .to_lowercase()
                        .ends_with_image()
                })
                .count()
        })
        .unwrap_or(0);
    DirStamp { modified, len }
}

trait EndsWithImage {
    fn ends_with_image(&self) -> bool;
}

impl EndsWithImage for str {
    fn ends_with_image(&self) -> bool {
        EXTENSIONS.iter().any(|ext| {
            self.rsplit_once('.')
                .is_some_and(|(_, ext_file)| ext_file.eq_ignore_ascii_case(ext))
        })
    }
}

fn scheme_ctor(name: &str) -> fn(Hct, bool, f64) -> DynamicScheme {
    match name {
        "tonal-spot" => DynamicScheme::tonal_spot,
        "vibrant" => DynamicScheme::vibrant,
        "expressive" => DynamicScheme::expressive,
        "neutral" => DynamicScheme::neutral,
        "fidelity" => DynamicScheme::fidelity,
        "monochrome" => DynamicScheme::monochrome,
        _ => DynamicScheme::content,
    }
}

fn scan(theme: &config::Theme) -> Vec<Wallpaper> {
    let ctor = scheme_ctor(&theme.scheme);
    let mut walls = Vec::new();

    let Ok(entries) = fs::read_dir(DIR) else {
        warn!("{DIR}: папки нет — работаем на запасной теме без обоев");
        return Vec::new();
    };

    let mut files: Vec<_> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().ends_with_image())
        .map(|e| e.path())
        .collect();
    files.sort();
    files.dedup();

    for path in files {
        let Some(file) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        match source_color(&path) {
            Ok(source) => {
                let scheme = ctor(Hct::from_int(source), theme.dark, 0.0);
                walls.push(Wallpaper {
                    file: file.to_string(),
                    name: file
                        .rsplit_once('.')
                        .map_or(file, |(stem, _)| stem)
                        .to_string(),
                    url: format!("/{DIR}/{file}"),
                    accent: hex(scheme.primary_palette.get(40.0)),
                    css: css_vars(&scheme, &format!("/{DIR}/{file}"), theme.dark),
                });
            }
            Err(error) => warn!(file, %error, "wallpaper skipped"),
        }
    }
    walls
}

fn source_color(path: &Path) -> Result<Argb, String> {
    let img = image::open(path).map_err(|e| format!("open: {e}"))?;
    let rgba = img.to_rgba8();
    let thumb = image::imageops::thumbnail(&rgba, THUMBNAIL, THUMBNAIL);
    let pixels: Vec<Argb> = thumb
        .pixels()
        .filter(|p| p.0[3] != 0)
        .map(|p| argb_from_rgb(p.0[0] as i32, p.0[1] as i32, p.0[2] as i32))
        .collect();
    if pixels.is_empty() {
        return Err("no opaque pixels".into());
    }
    let QuantizerResult { color_to_count, .. } = quantize_celebi(&pixels, QUANTIZE_COLORS);
    let ranked = ranked_suggestions(&color_to_count, &ScoreOptions::default());
    ranked
        .first()
        .copied()
        .ok_or_else(|| "empty score".to_string())
}

fn fallback(theme: &config::Theme) -> Wallpaper {
    let scheme = scheme_ctor(&theme.scheme)(Hct::from_int(FALLBACK_SOURCE), theme.dark, 0.0);
    Wallpaper {
        file: String::new(),
        name: "default".to_string(),
        url: String::new(),
        accent: hex(scheme.primary_palette.get(40.0)),
        css: css_vars(&scheme, "", theme.dark),
    }
}

fn hex(argb: Argb) -> String {
    format!("#{}", &hex_from_argb(argb)[2..])
}

fn rgba(argb: Argb, alpha: f64) -> String {
    let (r, g, b, _) = rgba_from_argb(argb);
    format!("rgba({r},{g},{b},{alpha:.2})")
}

pub fn css_vars(scheme: &DynamicScheme, url: &str, dark: bool) -> String {
    let wallpaper = if url.is_empty() {
        "none".to_string()
    } else {
        format!("url(\"{url}\")")
    };
    format!(
        ":root {{\n\
         color-scheme: {mode};\n\
         --bg: {bg};\n\
         --surface: {surface};\n\
         --surface-2: {surface_2};\n\
         --hover: {hover};\n\
         --text: {text};\n\
         --muted: {muted};\n\
         --accent: {accent};\n\
         --link: {link};\n\
         --line: {line};\n\
         --warn: {warn};\n\
         --danger: {danger};\n\
         --footer-bg: {footer_bg};\n\
         --footer-text: {footer_text};\n\
         --scroll-thumb: {scroll_thumb};\n\
         --header-bg: {header_bg};\n\
         --header-text: {header_text};\n\
         --wallpaper: {wallpaper};\n\
         --c-comment: {c_comment};\n\
         --c-keyword: {c_keyword};\n\
         --c-string: {c_string};\n\
         --c-constant: {c_constant};\n\
         --c-entity: {c_entity};\n\
         --c-support: {c_support};\n\
         }}",
        mode = if dark { "dark" } else { "light" },
        bg = hex(scheme.surface()),
        surface = hex(scheme.surface_container_low()),
        surface_2 = hex(scheme.surface_container()),
        hover = hex(scheme.surface_container_high()),
        text = hex(scheme.on_surface()),
        muted = hex(scheme.on_surface_variant()),
        accent = hex(scheme.primary_palette.get(40.0)),
        link = hex(scheme.primary()),
        line = hex(scheme.outline_variant()),
        warn = hex(scheme.tertiary()),
        danger = hex(scheme.error()),
        footer_bg = hex(scheme.surface_container_lowest()),
        footer_text = hex(scheme.on_surface_variant()),
        scroll_thumb = rgba(scheme.outline_variant(), 0.9),
        header_bg = hex(scheme.primary_container()),
        header_text = hex(scheme.on_primary_container()),
        wallpaper = wallpaper,
        c_comment = hex(scheme.on_surface_variant()),
        c_keyword = hex(scheme.primary()),
        c_string = hex(scheme.tertiary()),
        c_constant = hex(scheme.secondary()),
        c_entity = hex(scheme.primary_fixed_dim()),
        c_support = hex(scheme.tertiary_fixed_dim()),
    )
}
