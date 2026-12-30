//! `plugins.taskbar` 配置段（存储在 `data/config.json` 中，带默认值）。

use serde::{Deserialize, Serialize};

use crate::config::AppConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TaskbarPosition {
    Left,
    Center,
    #[default]
    Right,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TaskbarIcon {
    #[default]
    Command,
    Sparkle,
    Bolt,
    Layers,
}

impl TaskbarIcon {
    pub const ALL: &[(Self, &'static str, &'static str)] = &[
        (Self::Command, "command", "⌘ 命令符号"),
        (Self::Sparkle, "sparkle", "✦ 四芒星"),
        (Self::Bolt, "bolt", "⚡ 极简闪电"),
        (Self::Layers, "layers", "叠层清单"),
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Command => "command",
            Self::Sparkle => "sparkle",
            Self::Bolt => "bolt",
            Self::Layers => "layers",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "sparkle" => Self::Sparkle,
            "bolt" => Self::Bolt,
            "layers" => Self::Layers,
            _ => Self::Command,
        }
    }
}

pub const ICON_COLOR_PRESETS: &[(&str, &str)] = &[
    ("", "跟随主题"),
    ("#0078D4", "科技蓝"),
    ("#0EA5E9", "天青蓝"),
    ("#10B981", "翡翠绿"),
    ("#F59E0B", "琥珀橙"),
    ("#F43F5E", "珊瑚红"),
    ("#8B5CF6", "优雅紫"),
];

pub fn parse_hex_color(s: &str) -> Option<(u8, u8, u8)> {
    let hex = s.trim().strip_prefix('#').unwrap_or(s.trim());
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((r, g, b))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskbarConfig {
    pub enabled: bool,
    pub position: TaskbarPosition,
    pub icon: TaskbarIcon,
    pub icon_color: String,
    pub icon_size: i32,
    pub width: i32,
    pub offset_x: i32,
    pub label: String,
}

impl Default for TaskbarConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            position: TaskbarPosition::Right,
            icon: TaskbarIcon::Command,
            icon_color: "#0078D4".into(),
            icon_size: 20,
            width: 32,
            offset_x: 4,
            label: String::new(),
        }
    }
}

impl TaskbarConfig {
    pub fn from_app(cfg: &AppConfig) -> Self {
        let mut out = cfg
            .plugins
            .get("taskbar")
            .and_then(|v| serde_json::from_value::<Self>(v.clone()).ok())
            .unwrap_or_default();
        out.icon_size = out.icon_size.clamp(12, 36);
        out.width = out.width.clamp(24, 240);
        out.offset_x = out.offset_x.clamp(-200, 3840);
        out
    }

    pub fn load() -> Self {
        Self::from_app(&AppConfig::load())
    }

    pub fn save_to_app(&self, cfg: &mut AppConfig) {
        if let Ok(val) = serde_json::to_value(self) {
            cfg.plugins.insert("taskbar".into(), val);
            cfg.save();
        }
    }
}

impl TaskbarPosition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
            Self::Custom => "custom",
        }
    }
}
