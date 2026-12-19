use std::path::PathBuf;

use gpui::*;
use serde::{Deserialize, Serialize};

use crate::anim::lerp_hsla;

/// Theme mode: follow Windows `AppsUseLightTheme`, always Light, or always Dark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    FollowSystem,
    Light,
    Dark,
}

impl ThemeMode {
    pub const ALL: [Self; 3] = [Self::FollowSystem, Self::Light, Self::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Self::FollowSystem => "跟随系统",
            Self::Light => "浅色模式",
            Self::Dark => "深色模式",
        }
    }

    pub fn resolve_dark(self) -> bool {
        match self {
            Self::FollowSystem => !crate::win_native::is_system_light_theme(),
            Self::Light => false,
            Self::Dark => true,
        }
    }
}

/// Adaptive main navigation dock layout (referencing BiliPai `DesktopAdaptiveLayoutPolicy.kt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NavLayout {
    Left,
    Right,
    Bottom,
}

impl NavLayout {
    pub const ALL: [Self; 3] = [Self::Left, Self::Right, Self::Bottom];

    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "左侧栏",
            Self::Right => "右侧栏",
            Self::Bottom => "底部 Dock",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Left => "左侧",
            Self::Right => "右侧",
            Self::Bottom => "底部",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Bottom,
            Self::Bottom => Self::Left,
        }
    }
}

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

/// Returns portable storage directory: uses `<exe_dir>/data` when `<exe_dir>/data` or `<exe_dir>/.portable` exists,
/// otherwise falls back to `%LOCALAPPDATA%\PiliNara-GPUI`.
pub fn storage_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let portable_data = dir.join("data");
            let portable_flag = dir.join(".portable");
            if portable_data.is_dir() || portable_flag.exists() {
                let _ = std::fs::create_dir_all(&portable_data);
                return portable_data;
            }
        }
    }
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join("PiliNara-GPUI");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn is_portable_mode() -> bool {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.join("data").is_dir() || dir.join(".portable").exists();
        }
    }
    false
}

/// Persisted user preferences saved to `storage_dir()/settings.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedSettings {
    #[serde(default = "default_theme_mode")]
    pub theme_mode: ThemeMode,
    #[serde(default = "default_false")]
    pub is_dark: bool,
    #[serde(default = "default_accent")]
    pub accent: ThemeAccent,
    #[serde(default = "default_nav_layout")]
    pub nav_layout: NavLayout,
    #[serde(default = "default_false")]
    pub nav_collapsed: bool,
    #[serde(default = "default_true")]
    pub use_ambient_backdrop: bool,
    #[serde(default = "default_false")]
    pub dismiss_login_banner: bool,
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
    // M5-B Windows Desktop Integration
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default = "default_true")]
    pub enable_smtc: bool,
    #[serde(default = "default_true")]
    pub enable_aero_snap: bool,
    // M5-C Content Filter, Download Limit & WebDAV Backup
    #[serde(default)]
    pub blocked_tags: Vec<String>,
    #[serde(default)]
    pub download_limit_kbps: u64,
    #[serde(default)]
    pub webdav_url: String,
    #[serde(default)]
    pub webdav_user: String,
    #[serde(default)]
    pub webdav_pass: String,
    // M5-D Zero-Copy GPU HWND + Anime4K GLSL + libass Danmaku
    #[serde(default = "default_false")]
    pub enable_gpu_hwnd: bool,
    #[serde(default = "default_anime4k")]
    pub anime4k_preset: String,
    #[serde(default = "default_true")]
    pub enable_gpu_danmaku: bool,
}

fn default_true() -> bool {
    true
}
fn default_false() -> bool {
    false
}
fn default_theme_mode() -> ThemeMode {
    ThemeMode::FollowSystem
}
fn default_nav_layout() -> NavLayout {
    NavLayout::Left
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
fn default_anime4k() -> String {
    "off".into()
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
            theme_mode: ThemeMode::FollowSystem,
            is_dark: false,
            accent: ThemeAccent::ClassicBlue,
            nav_layout: NavLayout::Left,
            nav_collapsed: false,
            use_ambient_backdrop: true,
            dismiss_login_banner: false,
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
            close_to_tray: true,
            enable_smtc: true,
            enable_aero_snap: true,
            blocked_tags: Vec::new(),
            download_limit_kbps: 0,
            webdav_url: String::new(),
            webdav_user: String::new(),
            webdav_pass: String::new(),
            enable_gpu_hwnd: false,
            anime4k_preset: "off".into(),
            enable_gpu_danmaku: true,
        }
    }
}

impl PersistedSettings {
    pub fn path() -> PathBuf {
        storage_dir().join("settings.json")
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

/// Miuix (HyperOS) + BiliPai Liquid Glass 2.0 Design Tokens.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct MiuixTheme {
    pub is_dark: bool,
    pub theme_mode: ThemeMode,
    pub accent: ThemeAccent,
    pub liquid_tint: bool,
    pub use_ambient_backdrop: bool,
    pub bg_canvas: Hsla,
    pub ambient_left: Hsla,
    pub ambient_right: Hsla,
    pub bg_surface: Hsla,
    pub bg_card: Hsla,
    pub bg_card_hover: Hsla,
    pub bg_elevated: Hsla,
    pub bg_glass: Hsla,
    /// Soft frosted active navigation pill fill (BiliPai `FrostedSideBar` style).
    pub nav_active_bg: Hsla,
    pub nav_active_fg: Hsla,
    pub border_subtle: Hsla,
    pub border_glass: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub accent_blue: Hsla,
    pub accent_blue_soft: Hsla,
    pub accent_cyan: Hsla,
    pub accent_green: Hsla,
    pub accent_green_soft: Hsla,
    pub accent_pink: Hsla,
    pub switch_off: Hsla,
    pub font_sans: &'static str,
    pub font_mono: &'static str,
}

impl MiuixTheme {
    #[allow(dead_code)]
    pub fn build(
        is_dark: bool,
        accent: ThemeAccent,
        liquid_tint: bool,
    ) -> Self {
        Self::build_full(
            if is_dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            is_dark,
            accent,
            liquid_tint,
            true,
        )
    }

    pub fn build_full(
        theme_mode: ThemeMode,
        is_dark: bool,
        accent: ThemeAccent,
        liquid_tint: bool,
        use_ambient_backdrop: bool,
    ) -> Self {
        let primary: Hsla = rgb(accent.primary_hex()).into();
        let secondary: Hsla = rgb(accent.secondary_hex()).into();
        let primary_soft = primary.opacity(if is_dark { 0.19 } else { 0.12 });

        if is_dark {
            let base_canvas: Hsla = rgb(0x0E1015).into();
            let base_surface: Hsla = rgba(0x14171FED).into();
            let base_card: Hsla = rgba(0x1A1E27E6).into();
            let base_hover: Hsla = rgb(0x232834).into();
            let base_elevated: Hsla = rgb(0x222733).into();
            let tint = if liquid_tint { 0.05 } else { 0.0 };

            Self {
                is_dark: true,
                theme_mode,
                accent,
                liquid_tint,
                use_ambient_backdrop,
                bg_canvas: lerp_hsla(base_canvas, primary, tint * 0.55),
                ambient_left: lerp_hsla(rgb(0x1C1420).into(), rgb(0xFB7299).into(), 0.06),
                ambient_right: lerp_hsla(rgb(0x101826).into(), secondary, 0.09),
                bg_surface: lerp_hsla(base_surface, primary, tint * 0.8),
                bg_card: lerp_hsla(base_card, primary, tint * 0.7),
                bg_card_hover: lerp_hsla(base_hover, primary, if liquid_tint { 0.11 } else { 0.0 }),
                bg_elevated: lerp_hsla(base_elevated, primary, tint * 0.85),
                bg_glass: rgba(0x161922E0).into(),
                nav_active_bg: lerp_hsla(rgba(0x2B3344D9).into(), primary, 0.24),
                nav_active_fg: lerp_hsla(rgb(0xF3F5F8).into(), secondary, 0.25),
                border_subtle: rgba(0xFFFFFF12).into(),
                border_glass: if liquid_tint {
                    lerp_hsla(rgba(0xFFFFFF22).into(), primary, 0.25)
                } else {
                    rgba(0xFFFFFF20).into()
                },
                text_primary: rgb(0xF3F5F8).into(),
                text_secondary: rgb(0xA4ACB9).into(),
                text_muted: rgb(0x707887).into(),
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
            // Soft BiliPai pastel peach/pink -> sky blue frosted light palette!
            let base_canvas: Hsla = rgb(0xF2F5FA).into();
            let base_hover: Hsla = rgb(0xEDF2F9).into();
            let base_elevated: Hsla = rgb(0xEEF2F7).into();
            let tint = if liquid_tint { 0.045 } else { 0.0 };

            Self {
                is_dark: false,
                theme_mode,
                accent,
                liquid_tint,
                use_ambient_backdrop,
                bg_canvas: lerp_hsla(base_canvas, primary, tint),
                ambient_left: lerp_hsla(rgb(0xF7ECEF).into(), rgb(0xFB7299).into(), 0.08),
                ambient_right: lerp_hsla(rgb(0xE8F1FB).into(), primary, 0.09),
                bg_surface: rgba(0xFFFFFFD8).into(),
                bg_card: rgba(0xFFFFFFE8).into(),
                bg_card_hover: lerp_hsla(base_hover, primary, if liquid_tint { 0.08 } else { 0.0 }),
                bg_elevated: lerp_hsla(base_elevated, primary, tint * 0.9),
                bg_glass: rgba(0xFFFFFFE2).into(),
                nav_active_bg: lerp_hsla(rgba(0xDCE4F0E0).into(), primary, 0.14),
                nav_active_fg: lerp_hsla(rgb(0x1E2A3A).into(), primary, 0.55),
                border_subtle: rgba(0x0F172A12).into(),
                border_glass: if liquid_tint {
                    lerp_hsla(rgba(0x0F172A1C).into(), primary, 0.24)
                } else {
                    rgba(0x0F172A1A).into()
                },
                text_primary: rgb(0x171D26).into(),
                text_secondary: rgb(0x4E5A6B).into(),
                text_muted: rgb(0x7F8A9C).into(),
                accent_blue: primary,
                accent_blue_soft: primary_soft,
                accent_cyan: secondary,
                accent_green: rgb(0x16A34A).into(),
                accent_green_soft: rgba(0x16A34A1E).into(),
                accent_pink: rgb(0xFB7299).into(),
                switch_off: rgb(0xCBD5E1).into(),
                font_sans: "Microsoft YaHei UI",
                font_mono: "Cascadia Mono",
            }
        }
    }
}
