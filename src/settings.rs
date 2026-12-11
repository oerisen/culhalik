use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// "system" or one of: tr, tr_CY, az, en_US, en_GB, de, fr, es, ru
    pub language: String,
    /// Keypress debounce delay in milliseconds (default: 150ms)
    pub debounce_ms: u32,
    /// Editor monospace font size in pt
    pub editor_font_size: u32,
    /// Whether the ergonomic bottom DOT symbol bar is visible
    pub show_symbol_bar: bool,
    /// Default Graphviz layout engine
    pub layout_engine: String,
    /// Graphviz binary source: "auto", "host", or "bundled"
    pub graphviz_source: String,
    /// Workspace view mode: "editor", "preview", or "both"
    pub view_mode: String,
    /// Whether the first-run help/welcome dialog has been shown
    pub first_run_shown: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: "system".to_string(),
            debounce_ms: 150,
            editor_font_size: 11,
            show_symbol_bar: true,
            layout_engine: "dot".to_string(),
            graphviz_source: "auto".to_string(),
            view_mode: "both".to_string(),
            first_run_shown: false,
        }
    }
}

impl AppSettings {
    fn config_path() -> PathBuf {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        base.join("culhalik").join("settings.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = fs::read_to_string(&path)
            && let Ok(parsed) = serde_json::from_str::<Self>(&raw)
        {
            return parsed;
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }
}
