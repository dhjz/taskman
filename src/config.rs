use std::path::PathBuf;

use cpui::Appearance;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn to_appearance(self) -> Appearance {
        match self {
            Self::System => Appearance::System,
            Self::Light => Appearance::Light,
            Self::Dark => Appearance::Dark,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub theme: ThemeMode,
    /// Sampling interval in milliseconds (500, 1000, 2000, 5000).
    pub refresh_ms: u64,
    pub close_to_tray: bool,
    pub show_on_startup: bool,
    pub win_w: u32,
    pub win_h: u32,
    pub detail_panel_width: u32,
    /// When true (default), KPI cards hide line 4 (hardware model/spec name) for a compact header.
    pub kpi_compact: bool,
    pub group_processes: bool,
    /// Global wake hotkey text, e.g. "Ctrl+Alt+T". Empty disables global hotkey.
    pub global_hotkey: String,
    pub confirm_kill: bool,
    /// Process list sort state (default: column 0 = Name, ascending).
    pub proc_sort_col: usize,
    pub proc_sort_desc: bool,
    /// Startup list sort state (default: column 0 = Name, ascending).
    pub startup_sort_col: usize,
    pub startup_sort_desc: bool,
    /// Connections list sort state (default: column 2 = Local Port, ascending).
    pub conn_sort_col: usize,
    pub conn_sort_desc: bool,
    /// Connections protocol filter ("all" | "tcp" | "udp" | "listen").
    pub conn_filter: String,
    /// GitHub release mirror prefix for checking/downloading updates. Empty means direct GitHub.
    pub update_mirror: String,
    /// Per-plugin configuration sections stored in `data/config.json`.
    pub plugins: serde_json::Map<String, serde_json::Value>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            refresh_ms: 1000,
            close_to_tray: true,
            show_on_startup: true,
            win_w: 1160,
            win_h: 740,
            detail_panel_width: 300,
            kpi_compact: true,
            group_processes: true,
            global_hotkey: String::new(),
            confirm_kill: true,
            proc_sort_col: 0,
            proc_sort_desc: false,
            startup_sort_col: 0,
            startup_sort_desc: false,
            conn_sort_col: 2,
            conn_sort_desc: false,
            conn_filter: "all".into(),
            update_mirror: "https://x.199311.xyz/".into(),
            plugins: serde_json::Map::new(),
        }
    }
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn data_dir() -> PathBuf {
    exe_dir().join("data")
}

/// Stores portable configuration in `<exe_dir>\data\config.json`.
pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

impl AppConfig {
    pub fn load() -> Self {
        let path = config_path();
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Ok(mut cfg) = serde_json::from_str::<Self>(&text)
        {
            if !matches!(cfg.refresh_ms, 500 | 1000 | 2000 | 5000) {
                cfg.refresh_ms = 1000;
            }
            cfg.win_w = cfg.win_w.clamp(880, 3840);
            cfg.win_h = cfg.win_h.clamp(560, 2160);
            cfg.detail_panel_width = cfg.detail_panel_width.clamp(240, 480);
            return cfg;
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }
}

/// Parsed Win32 global hotkey (modifiers + virtual key code).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedHotkey {
    pub mods: u32,
    pub vk: u32,
}

/// Parses combinations like `Ctrl+Alt+T`, `Ctrl+Shift+M`, `Win+Shift+F1`.
/// Returns `Ok(None)` if empty.
pub fn parse_hotkey(spec: &str) -> Result<Option<ParsedHotkey>, String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    const MOD_ALT: u32 = 0x0001;
    const MOD_CONTROL: u32 = 0x0002;
    const MOD_SHIFT: u32 = 0x0004;
    const MOD_WIN: u32 = 0x0008;
    const MOD_NOREPEAT: u32 = 0x4000;

    let mut mods = MOD_NOREPEAT;
    let mut vk: Option<u32> = None;

    for raw in trimmed.split('+') {
        let tok = raw.trim().to_ascii_uppercase();
        if tok.is_empty() {
            continue;
        }
        match tok.as_str() {
            "CTRL" | "CONTROL" => mods |= MOD_CONTROL,
            "ALT" => mods |= MOD_ALT,
            "SHIFT" => mods |= MOD_SHIFT,
            "WIN" | "META" | "SUPER" => mods |= MOD_WIN,
            other => {
                if vk.is_some() {
                    return Err(format!("只能包含一个主键，发现多余按键：{other}"));
                }
                vk = Some(parse_vk(other).ok_or_else(|| format!("不支持的按键：{other}"))?);
            }
        }
    }

    let Some(vk) = vk else {
        return Err("请指定一个主键（例如 Ctrl+Alt+T 或 Ctrl+Shift+F9）".into());
    };
    if (mods & (MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_WIN)) == 0 {
        return Err("全局快捷键至少需要一个修饰键（Ctrl / Alt / Shift / Win）".into());
    }
    Ok(Some(ParsedHotkey { mods, vk }))
}

fn parse_vk(key: &str) -> Option<u32> {
    if key.len() == 1 {
        let b = key.as_bytes()[0];
        if b.is_ascii_uppercase() || b.is_ascii_digit() {
            return Some(u32::from(b));
        }
    }
    if let Some(rest) = key.strip_prefix('F')
        && let Ok(n) = rest.parse::<u32>()
        && (1..=12).contains(&n)
    {
        return Some(0x70 + (n - 1));
    }
    match key {
        "ESC" | "ESCAPE" => Some(0x1B),
        "SPACE" => Some(0x20),
        "TAB" => Some(0x09),
        "ENTER" | "RETURN" => Some(0x0D),
        "INS" | "INSERT" => Some(0x2D),
        "DEL" | "DELETE" => Some(0x2E),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PGUP" | "PAGEUP" => Some(0x21),
        "PGDN" | "PAGEDOWN" => Some(0x22),
        _ => None,
    }
}
