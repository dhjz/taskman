use cpui::{Color, Theme};

/// macOS Sequoia / Windows-crisp inspired Light & Dark palette tokens.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub sidebar_bg: Color,
    pub canvas_bg: Color,
    pub card_bg: Color,
    pub subtle_bg: Color,
    pub header_bg: Color,
    pub border_soft: Color,
    pub divider: Color,
    pub accent: Color,
    pub accent_fill: Color,
    pub accent_text: Color,
    pub accent_soft: Color,
    pub cpu: Color,
    pub cpu_soft: Color,
    pub mem: Color,
    pub mem_soft: Color,
    pub disk: Color,
    pub disk_soft: Color,
    pub net: Color,
    pub net_soft: Color,
    pub gpu: Color,
    pub gpu_soft: Color,
    pub ok: Color,
    pub ok_text: Color,
    pub ok_soft: Color,
    pub warn: Color,
    pub warn_text: Color,
    pub warn_soft: Color,
    pub danger: Color,
    pub danger_text: Color,
    pub danger_soft: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_tertiary: Color,
    pub is_dark: bool,
}

impl Palette {
    pub fn from_theme(theme: &Theme) -> Self {
        if theme.is_dark() {
            Self {
                sidebar_bg: Color::hex(0x141416),
                canvas_bg: Color::hex(0x0B0B0D),
                card_bg: Color::hex(0x1C1C1E),
                subtle_bg: Color::hex(0x26262A),
                header_bg: Color::hex(0x141416),
                border_soft: Color::hex(0x2C2C32),
                divider: Color::hex(0x26262B),
                accent: Color::hex(0x0A84FF),
                accent_fill: Color::hex(0x0974DF),
                accent_text: Color::hex(0x4DA6FF),
                accent_soft: Color::hex(0x0A84FF).alpha(0.18),
                cpu: Color::hex(0x3AA0FF),
                cpu_soft: Color::hex(0x3AA0FF).alpha(0.16),
                mem: Color::hex(0x9E7BFF),
                mem_soft: Color::hex(0x9E7BFF).alpha(0.16),
                disk: Color::hex(0xF5A623),
                disk_soft: Color::hex(0xF5A623).alpha(0.16),
                net: Color::hex(0x30D158),
                net_soft: Color::hex(0x30D158).alpha(0.16),
                gpu: Color::hex(0xFF5C8A),
                gpu_soft: Color::hex(0xFF5C8A).alpha(0.16),
                ok: Color::hex(0x30D158),
                ok_text: Color::hex(0x4CE073),
                ok_soft: Color::hex(0x30D158).alpha(0.16),
                warn: Color::hex(0xFF9F0A),
                warn_text: Color::hex(0xFFB340),
                warn_soft: Color::hex(0xFF9F0A).alpha(0.16),
                danger: Color::hex(0xFF453A),
                danger_text: Color::hex(0xFF6961),
                danger_soft: Color::hex(0xFF453A).alpha(0.16),
                text_primary: Color::hex(0xF5F5F7),
                text_secondary: Color::hex(0xB0B0B8),
                text_tertiary: Color::hex(0x909098),
                is_dark: true,
            }
        } else {
            Self {
                sidebar_bg: Color::hex(0xF5F5F7),
                canvas_bg: Color::hex(0xF2F2F7),
                card_bg: Color::hex(0xFFFFFF),
                subtle_bg: Color::hex(0xEBEBF0),
                header_bg: Color::hex(0xF9F9FB),
                border_soft: Color::hex(0xE0E0E6),
                divider: Color::hex(0xE5E5EA),
                accent: Color::hex(0x007AFF),
                accent_fill: Color::hex(0x006CE0),
                accent_text: Color::hex(0x005EC4),
                accent_soft: Color::hex(0x007AFF).alpha(0.11),
                cpu: Color::hex(0x0077D9),
                cpu_soft: Color::hex(0x0077D9).alpha(0.10),
                mem: Color::hex(0x6C4FD6),
                mem_soft: Color::hex(0x6C4FD6).alpha(0.10),
                disk: Color::hex(0xD98200),
                disk_soft: Color::hex(0xD98200).alpha(0.11),
                net: Color::hex(0x16A34A),
                net_soft: Color::hex(0x16A34A).alpha(0.10),
                gpu: Color::hex(0xDB2777),
                gpu_soft: Color::hex(0xDB2777).alpha(0.10),
                ok: Color::hex(0x28CD41),
                ok_text: Color::hex(0x177531),
                ok_soft: Color::hex(0x34C759).alpha(0.12),
                warn: Color::hex(0xFF9500),
                warn_text: Color::hex(0x9A5400),
                warn_soft: Color::hex(0xFF9500).alpha(0.13),
                danger: Color::hex(0xFF3B30),
                danger_text: Color::hex(0xC4241C),
                danger_soft: Color::hex(0xFF3B30).alpha(0.11),
                text_primary: Color::hex(0x1D1D1F),
                text_secondary: Color::hex(0x525258),
                text_tertiary: Color::hex(0x636369),
                is_dark: false,
            }
        }
    }

    /// Subtle cell heat tint matching Windows Task Manager / Argus visual cues.
    pub fn heat_bg(&self, ratio: f32) -> Option<Color> {
        let r = ratio.clamp(0.0, 1.0);
        if r < 0.03 {
            return None;
        }
        let alpha = if self.is_dark {
            0.08 + r * 0.28
        } else {
            0.08 + r * 0.30
        };
        if r >= 0.70 {
            Some(self.danger.alpha(alpha))
        } else if r >= 0.30 {
            Some(self.warn.alpha(alpha))
        } else {
            Some(self.warn.alpha(alpha * 0.85))
        }
    }
}

pub fn light_theme() -> Theme {
    Theme {
        background: Color::hex(0xF2F2F7),
        foreground: Color::hex(0x1D1D1F),
        surface: Color::hex(0xFFFFFF),
        muted: Color::hex(0xE8E8ED),
        muted_foreground: Color::hex(0x525258),
        border: Color::hex(0xDCDCE1),
        border_strong: Color::hex(0xC7C7CC),
        accent: Color::hex(0x006CE0),
        accent_hover: Color::hex(0x005EC4),
        accent_active: Color::hex(0x004FA6),
        accent_foreground: Color::hex(0xFFFFFF),
        secondary: Color::hex(0xE5E5EA),
        secondary_foreground: Color::hex(0x1D1D1F),
        danger: Color::hex(0xD93026),
        danger_hover: Color::hex(0xC4241C),
        danger_active: Color::hex(0xAD1E17),
        danger_foreground: Color::hex(0xFFFFFF),
        success: Color::hex(0x177531),
        warning: Color::hex(0x9A5400),
        ring: Color::hex(0x007AFF).alpha(0.36),
        shadow: Color::hex(0x000000).alpha(0.06),
        selection: Color::hex(0x007AFF).alpha(0.18),
        radius_sm: 6.0,
        radius: 10.0,
        radius_lg: 14.0,
        control_height_sm: 26.0,
        control_height: 30.0,
        control_height_lg: 36.0,
        row_height: 34.0,
        motion: 0.0, // Zero built-in animations for minimal CPU overhead.
        ..Theme::light()
    }
}

pub fn dark_theme() -> Theme {
    Theme {
        background: Color::hex(0x0B0B0D),
        foreground: Color::hex(0xF5F5F7),
        surface: Color::hex(0x1C1C1E),
        muted: Color::hex(0x28282C),
        muted_foreground: Color::hex(0xB0B0B8),
        border: Color::hex(0x2F2F34),
        border_strong: Color::hex(0x48484E),
        accent: Color::hex(0x0974DF),
        accent_hover: Color::hex(0x2188F2),
        accent_active: Color::hex(0x0066CC),
        accent_foreground: Color::hex(0xFFFFFF),
        secondary: Color::hex(0x2C2C30),
        secondary_foreground: Color::hex(0xF5F5F7),
        danger: Color::hex(0xD93026),
        danger_hover: Color::hex(0xE8443A),
        danger_active: Color::hex(0xBD241B),
        danger_foreground: Color::hex(0xFFFFFF),
        success: Color::hex(0x30D158),
        warning: Color::hex(0xFF9F0A),
        ring: Color::hex(0x0A84FF).alpha(0.45),
        shadow: Color::hex(0x000000).alpha(0.40),
        selection: Color::hex(0x0A84FF).alpha(0.28),
        radius_sm: 6.0,
        radius: 10.0,
        radius_lg: 14.0,
        control_height_sm: 26.0,
        control_height: 30.0,
        control_height_lg: 36.0,
        row_height: 34.0,
        motion: 0.0, // Zero built-in animations for minimal CPU overhead.
        ..Theme::dark()
    }
}
