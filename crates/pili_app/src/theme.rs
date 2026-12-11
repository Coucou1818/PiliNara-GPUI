use std::path::PathBuf;

use gpui::*;
use serde::{Deserialize, Serialize};

use crate::anim::lerp_hsla;

/// Curated 12-color Miuix / BiliPai Accent Seed Palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeAccent {
    ClassicBlue,
    SakuraPink,
    SkyBlue,
    MintGreen,
    DreamPurple,
    VibrantOrange,
    CoralRed,
    JadeCyan,
    IndigoSky,
    AmberGold,
    NebulaViolet,
    MistSlate,
}

impl ThemeAccent {
    pub const ALL: [Self; 12] = [
        Self::ClassicBlue,
        Self::SakuraPink,
        Self::SkyBlue,
        Self::MintGreen,
        Self::DreamPurple,
        Self::VibrantOrange,
        Self::CoralRed,
        Self::JadeCyan,
        Self::IndigoSky,
        Self::AmberGold,
        Self::NebulaViolet,
        Self::MistSlate,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::ClassicBlue => "经典蓝",
            Self::SakuraPink => "樱花粉",
            Self::SkyBlue => "晴空蓝",
            Self::MintGreen => "薄荷绿",
            Self::DreamPurple => "梦幻紫",
            Self::VibrantOrange => "活力橙",
            Self::CoralRed => "珊瑚红",
            Self::JadeCyan => "翡翠青",
            Self::IndigoSky => "靛空蓝",
            Self::AmberGold => "琥珀金",
            Self::NebulaViolet => "星云紫",
            Self::MistSlate => "雾霭蓝灰",
        }
    }

    pub fn primary_hex(self) -> u32 {
        match self {
            Self::ClassicBlue => 0x2B7FFF,
            Self::SakuraPink => 0xFB7299,
            Self::SkyBlue => 0x0EA5E9,
            Self::MintGreen => 0x10B981,
            Self::DreamPurple => 0x8B5CF6,
            Self::VibrantOrange => 0xF97316,
            Self::CoralRed => 0xF43F5E,
            Self::JadeCyan => 0x06B6D4,
            Self::IndigoSky => 0x4F46E5,
            Self::AmberGold => 0xEAB308,
            Self::NebulaViolet => 0xA855F7,
            Self::MistSlate => 0x64748B,
        }
    }

    /// Paired vibrant companion accent for gradients, sliders, and danmaku energy curve.
    pub fn secondary_hex(self) -> u32 {
        match self {
            Self::ClassicBlue => 0x22D3EE,
            Self::SakuraPink => 0xFF9DB5,
            Self::SkyBlue => 0x38BDF8,
            Self::MintGreen => 0x34D399,
            Self::DreamPurple => 0xC084FC,
            Self::VibrantOrange => 0xFBBF24,
            Self::CoralRed => 0xFB7185,
            Self::JadeCyan => 0x67E8F9,
            Self::IndigoSky => 0x818CF8,
            Self::AmberGold => 0xFDE047,
            Self::NebulaViolet => 0xE879F9,
            Self::MistSlate => 0x94A3B8,
        }
    }
}

/// Dock position for the followed UP selector panel on the Dynamic page (PiliNara/PiliPlus style).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpPanelPosition {
    Top,
    Left,
    Right,
}

impl UpPanelPosition {
    pub const ALL: [Self; 3] = [Self::Top, Self::Left, Self::Right];

    pub fn label(self) -> &'static str {
        match self {
            Self::Top => "上方横幅",
            Self::Left => "左侧栏",
            Self::Right => "右侧栏",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Top => "上方",
            Self::Left => "左侧",
            Self::Right => "右侧",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Self::Top => "顶部横向滚动头像横幅，下方全宽 4 列视频流",
            Self::Left => "左侧垂直停靠 UP 列表，右侧 3 列视频流",
            Self::Right => "主视频流居左，右侧垂直停靠 UP 选择栏",
        }
    }
}

/// Persisted user preferences saved to `%LOCALAPPDATA%\PiliNara-GPUI\settings.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedSettings {
    #[serde(default = "default_true")]
    pub is_dark: bool,
    #[serde(default = "default_accent")]
    pub accent: ThemeAccent,
    #[serde(default = "default_true")]
    pub enable_danmaku_merge: bool,
    #[serde(default = "default_true")]
    pub show_hud_pill: bool,
    #[serde(default = "default_true")]
    pub enable_stream_proxy: bool,
    #[serde(default = "default_concurrency")]
    pub concurrency: u32,
    #[serde(default = "default_volume")]
    pub volume_pct: f64,
    #[serde(default = "default_norm_mode")]
    pub norm_mode: String,
    #[serde(default = "default_true")]
    pub liquid_tint: bool,
    #[serde(default = "default_up_panel_pos")]
    pub dynamic_up_panel_pos: UpPanelPosition,
    // M4 Playback & Codec & HDR preferences
    #[serde(default = "default_hwdec")]
    pub hwdec_mode: String,
    #[serde(default = "default_qn")]
    pub preferred_qn: u32,
    #[serde(default = "default_codec")]
    pub preferred_codec: String,
    #[serde(default = "default_tonemap")]
    pub hdr_tonemap: String,
    #[serde(default = "default_true")]
    pub enable_sponsorblock: bool,
    #[serde(default = "default_true")]
    pub sponsorblock_auto_skip: bool,
    #[serde(default = "default_true")]
    pub auto_resume_history: bool,
    // M4 Danmaku & WebMask granular preferences
    #[serde(default = "default_true")]
    pub enable_webmask: bool,
    #[serde(default = "default_one")]
    pub danmaku_font_scale: f32,
    #[serde(default = "default_dm_opacity")]
    pub danmaku_opacity: f32,
    #[serde(default = "default_one")]
    pub danmaku_speed: f32,
    #[serde(default = "default_dm_area")]
    pub danmaku_area: f32,
    #[serde(default = "default_true")]
    pub danmaku_show_scroll: bool,
    #[serde(default = "default_true")]
    pub danmaku_show_top: bool,
    #[serde(default = "default_true")]
    pub danmaku_show_bottom: bool,
    #[serde(default = "default_true")]
    pub danmaku_show_color: bool,
    #[serde(default)]
    pub danmaku_block_keywords: Vec<String>,
    #[serde(default)]
    pub blocked_ups: Vec<String>,
}

fn default_true() -> bool {
    true
}
fn default_accent() -> ThemeAccent {
    ThemeAccent::ClassicBlue
}
fn default_concurrency() -> u32 {
    4
}
fn default_volume() -> f64 {
    100.0
}
fn default_norm_mode() -> String {
    "dynaudnorm_boost".into()
}
fn default_up_panel_pos() -> UpPanelPosition {
    UpPanelPosition::Top
}
fn default_hwdec() -> String {
    "d3d11va-copy".into()
}
fn default_qn() -> u32 {
    120
}
fn default_codec() -> String {
    "HEVC".into()
}
fn default_tonemap() -> String {
    "bt.2390".into()
}
fn default_one() -> f32 {
    1.0
}
fn default_dm_opacity() -> f32 {
    0.95
}
fn default_dm_area() -> f32 {
    0.65
}

impl Default for PersistedSettings {
    fn default() -> Self {
        Self {
            is_dark: true,
            accent: ThemeAccent::ClassicBlue,
            enable_danmaku_merge: true,
            show_hud_pill: true,
            enable_stream_proxy: true,
            concurrency: 4,
            volume_pct: 100.0,
            norm_mode: "dynaudnorm_boost".into(),
            liquid_tint: true,
            dynamic_up_panel_pos: UpPanelPosition::Top,
            hwdec_mode: "d3d11va-copy".into(),
            preferred_qn: 120,
            preferred_codec: "HEVC".into(),
            hdr_tonemap: "bt.2390".into(),
            enable_sponsorblock: true,
            sponsorblock_auto_skip: true,
            auto_resume_history: true,
            enable_webmask: true,
            danmaku_font_scale: 1.0,
            danmaku_opacity: 0.95,
            danmaku_speed: 1.0,
            danmaku_area: 0.65,
            danmaku_show_scroll: true,
            danmaku_show_top: true,
            danmaku_show_bottom: true,
            danmaku_show_color: true,
            danmaku_block_keywords: Vec::new(),
            blocked_ups: Vec::new(),
        }
    }
}

impl PersistedSettings {
    fn path() -> PathBuf {
        let base = std::env::var("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        base.join("PiliNara-GPUI").join("settings.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let p = Self::path();
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, json);
        }
    }
}

/// Miuix (HyperOS) + BiliPai Liquid Accent Design Tokens.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct MiuixTheme {
    pub is_dark: bool,
    pub accent: ThemeAccent,
    pub liquid_tint: bool,
    pub bg_canvas: Hsla,
    pub bg_surface: Hsla,
    pub bg_card: Hsla,
    pub bg_card_hover: Hsla,
    pub bg_elevated: Hsla,
    pub bg_glass: Hsla,
    pub border_subtle: Hsla,
    pub border_glass: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    /// Dynamic primary accent color (follows ThemeAccent selection)
    pub accent_blue: Hsla,
    /// Soft translucent primary container fill (BiliPai LiquidAccentColorScheme style)
    pub accent_blue_soft: Hsla,
    /// Dynamic secondary accent color for gradients, energy curves & live badges
    pub accent_cyan: Hsla,
    /// Status running green
    pub accent_green: Hsla,
    pub accent_green_soft: Hsla,
    /// Live/Bilibili pink badge
    pub accent_pink: Hsla,
    pub switch_off: Hsla,
    pub font_sans: &'static str,
    pub font_mono: &'static str,
}

impl MiuixTheme {
    pub fn build(is_dark: bool, accent: ThemeAccent, liquid_tint: bool) -> Self {
        let primary: Hsla = rgb(accent.primary_hex()).into();
        let secondary: Hsla = rgb(accent.secondary_hex()).into();
        let primary_soft = primary.opacity(if is_dark { 0.19 } else { 0.14 });

        if is_dark {
            let base_canvas: Hsla = rgb(0x0E1014).into();
            let base_surface: Hsla = rgb(0x14171E).into();
            let base_card: Hsla = rgb(0x1A1D24).into();
            let base_hover: Hsla = rgb(0x222630).into();
            let base_elevated: Hsla = rgb(0x232732).into();

            // Subtle BiliPai Liquid Accent tint blended onto dark surfaces
            let tint = if liquid_tint { 0.045 } else { 0.0 };
            Self {
                is_dark: true,
                accent,
                liquid_tint,
                bg_canvas: lerp_hsla(base_canvas, primary, tint * 0.55),
                bg_surface: lerp_hsla(base_surface, primary, tint * 0.85),
                bg_card: lerp_hsla(base_card, primary, tint * 0.75),
                bg_card_hover: lerp_hsla(base_hover, primary, if liquid_tint { 0.11 } else { 0.0 }),
                bg_elevated: lerp_hsla(base_elevated, primary, tint * 0.9),
                bg_glass: rgba(0x161922DB).into(),
                border_subtle: rgba(0xFFFFFF12).into(),
                border_glass: if liquid_tint {
                    lerp_hsla(rgba(0xFFFFFF22).into(), primary, 0.25)
                } else {
                    rgba(0xFFFFFF20).into()
                },
                text_primary: rgb(0xF3F5F8).into(),
                text_secondary: rgb(0xA4ACB9).into(),
                text_muted: rgb(0x6E7685).into(),
                accent_blue: primary,
                accent_blue_soft: primary_soft,
                accent_cyan: secondary,
                accent_green: rgb(0x22C55E).into(),
                accent_green_soft: rgba(0x22C55E24).into(),
                accent_pink: rgb(0xFB7299).into(),
                switch_off: rgb(0x323744).into(),
                font_sans: "Microsoft YaHei UI",
                font_mono: "Cascadia Mono",
            }
        } else {
            let base_canvas: Hsla = rgb(0xF4F6F9).into();
            let base_hover: Hsla = rgb(0xEEF2F8).into();
            let base_elevated: Hsla = rgb(0xEAEEF5).into();
            let tint = if liquid_tint { 0.055 } else { 0.0 };
            Self {
                is_dark: false,
                accent,
                liquid_tint,
                bg_canvas: lerp_hsla(base_canvas, primary, tint),
                bg_surface: rgb(0xFFFFFF).into(),
                bg_card: rgb(0xFFFFFF).into(),
                bg_card_hover: lerp_hsla(base_hover, primary, if liquid_tint { 0.09 } else { 0.0 }),
                bg_elevated: lerp_hsla(base_elevated, primary, tint * 1.1),
                bg_glass: rgba(0xFFFFFFDF).into(),
                border_subtle: rgba(0x0F172A12).into(),
                border_glass: if liquid_tint {
                    lerp_hsla(rgba(0x0F172A1A).into(), primary, 0.28)
                } else {
                    rgba(0x0F172A1A).into()
                },
                text_primary: rgb(0x111827).into(),
                text_secondary: rgb(0x4B5563).into(),
                text_muted: rgb(0x8892A2).into(),
                accent_blue: primary,
                accent_blue_soft: primary_soft,
                accent_cyan: secondary,
                accent_green: rgb(0x16A34A).into(),
                accent_green_soft: rgba(0x16A34A1E).into(),
                accent_pink: rgb(0xFB7299).into(),
                switch_off: rgb(0xD1D5DB).into(),
                font_sans: "Microsoft YaHei UI",
                font_mono: "Cascadia Mono",
            }
        }
    }
}
