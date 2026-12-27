use std::fs;
use std::path::PathBuf;

use crate::config::{builtin_themes, AppSettings, CursorShape, Rgba, SnapMode, Theme};

pub fn app_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn config_path() -> PathBuf {
    app_dir().join("config.toml")
}

pub fn themes_dir() -> PathBuf {
    app_dir().join("themes")
}

fn parse_bool(v: &str) -> Option<bool> {
    match v.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn strip_quotes(s: &str) -> String {
    let t = s.trim();
    t.trim_matches('"').trim_matches('\'').to_string()
}

pub fn load_settings() -> AppSettings {
    let mut cfg = AppSettings::default();
    let path = config_path();
    let Ok(text) = fs::read_to_string(&path) else {
        save_settings(&cfg);
        return cfg;
    };

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "enabled" => if let Some(b) = parse_bool(val) { cfg.enabled = b; },
            "shape" => cfg.shape = CursorShape::from_id(&strip_quotes(val)),
            "theme_idx" => if let Ok(i) = val.parse::<usize>() { cfg.theme_idx = i; },
            "hide_native" => if let Some(b) = parse_bool(val) { cfg.hide_native = b; },
            "motion_blur" => if let Some(b) = parse_bool(val) { cfg.motion_blur = b; },
            "ripples" => if let Some(b) = parse_bool(val) { cfg.ripples = b; },
            "sparks" => if let Some(b) = parse_bool(val) { cfg.sparks = b; },
            "lean" => if let Some(b) = parse_bool(val) { cfg.lean = b; },
            "glider_rotate" => if let Some(b) = parse_bool(val) { cfg.glider_rotate = b; },
            "idle_breath" => if let Some(b) = parse_bool(val) { cfg.idle_breath = b; },
            "size_scale" => if let Ok(f) = val.parse::<f32>() { cfg.size_scale = f.clamp(0.8, 1.9); },
            "smart_snap" => if let Some(b) = parse_bool(val) { cfg.smart_snap = b; },
            "snap_mode" => cfg.snap_mode = SnapMode::from_id(&strip_quotes(val)),
            "snap_opacity" => if let Ok(f) = val.parse::<f32>() { cfg.snap_opacity = f.clamp(0.15, 1.0); },
            "ui_accent" => if let Ok(i) = val.parse::<usize>() { cfg.ui_accent = i.min(2); },
            "ui_dark" => if let Some(b) = parse_bool(val) { cfg.ui_dark = b; },
            "game_auto_pause" => if let Some(b) = parse_bool(val) { cfg.game_auto_pause = b; },
            "find_on_shake" => if let Some(b) = parse_bool(val) { cfg.find_on_shake = b; },
            "auto_start" => if let Some(b) = parse_bool(val) { cfg.auto_start = b; },
            "excluded_apps" => {
                let inner = val.trim_start_matches('[').trim_end_matches(']');
                let list: Vec<String> = inner
                    .split(',')
                    .map(|s| strip_quotes(s).to_ascii_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect();
                if !list.is_empty() {
                    cfg.excluded_apps = list;
                }
            }
            _ => {}
        }
    }
    cfg
}

pub fn save_settings(cfg: &AppSettings) {
    let excl = cfg
        .excluded_apps
        .iter()
        .map(|s| format!("\"{}\"", s))
        .collect::<Vec<_>>()
        .join(", ");

    let content = format!(
        "# Smooth Cursor v0.2 Configuration\n\
         # Edit excluded_apps or drop custom .toml themes in the themes/ folder!\n\n\
         enabled = {}\n\
         shape = \"{}\"\n\
         theme_idx = {}\n\
         size_scale = {:.2}\n\
         hide_native = {}\n\
         motion_blur = {}\n\
         ripples = {}\n\
         sparks = {}\n\
         lean = {}\n\
         glider_rotate = {}\n\
         idle_breath = {}\n\
         smart_snap = {}\n\
         snap_mode = \"{}\"\n\
         snap_opacity = {:.2}\n\
         ui_accent = {}\n\
         ui_dark = {}\n\
         game_auto_pause = {}\n\
         find_on_shake = {}\n\
         auto_start = {}\n\
         excluded_apps = [{}]\n",
        cfg.enabled,
        cfg.shape.id(),
        cfg.theme_idx,
        cfg.size_scale,
        cfg.hide_native,
        cfg.motion_blur,
        cfg.ripples,
        cfg.sparks,
        cfg.lean,
        cfg.glider_rotate,
        cfg.idle_breath,
        cfg.smart_snap,
        cfg.snap_mode.id(),
        cfg.snap_opacity,
        cfg.ui_accent,
        cfg.ui_dark,
        cfg.game_auto_pause,
        cfg.find_on_shake,
        cfg.auto_start,
        excl
    );
    let _ = fs::write(config_path(), content);
}

/// Ensures themes/ directory exists with a sample shareable theme, then loads all built-in + custom themes.
pub fn load_all_themes() -> Vec<Theme> {
    let mut themes = builtin_themes();
    let dir = themes_dir();
    if !dir.exists() {
        let _ = fs::create_dir_all(&dir);
        let sample = "# Custom Smooth Cursor Theme\n\
                      name = \"Arctic Sage\"\n\
                      fill = \"#141A22\"\n\
                      stroke = \"#EAF2F8\"\n\
                      accent = \"#4FB286\"\n\
                      accent2 = \"#6C8CFF\"\n";
        let _ = fs::write(dir.join("arctic-sage.toml"), sample);
    }

    if let Ok(entries) = fs::read_dir(&dir) {
        let mut paths: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("toml"))
            .collect();
        paths.sort();

        for path in paths {
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let mut name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Custom")
                .to_string();
            let mut fill = Rgba::new(17, 24, 39, 255);
            let mut stroke = Rgba::new(255, 255, 255, 255);
            let mut accent = Rgba::new(108, 140, 255, 255);
            let mut accent2 = Rgba::new(79, 178, 134, 255);

            for raw in text.lines() {
                let line = raw.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                let Some((k, v)) = line.split_once('=') else {
                    continue;
                };
                match k.trim() {
                    "name" => name = strip_quotes(v),
                    "fill" => if let Some(c) = Rgba::from_hex(&strip_quotes(v)) { fill = c; },
                    "stroke" => if let Some(c) = Rgba::from_hex(&strip_quotes(v)) { stroke = c; },
                    "accent" => if let Some(c) = Rgba::from_hex(&strip_quotes(v)) { accent = c; },
                    "accent2" => if let Some(c) = Rgba::from_hex(&strip_quotes(v)) { accent2 = c; },
                    _ => {}
                }
            }
            themes.push(Theme {
                name,
                fill,
                stroke,
                accent,
                accent2,
            });
        }
    }
    themes
}
