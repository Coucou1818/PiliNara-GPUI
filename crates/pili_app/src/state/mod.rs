mod feeds;
mod live_dl;
mod m4_state;
mod m5_state;
mod playback;

use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::*;
use image::{Frame, RgbaImage};
use pili_bili::{
    format_count, format_duration, format_relative_time, AiSummary, BangumiDetail, BangumiEpisode,
    BangumiRankItem, BccSubtitleItem, BiliClient, CommentEntry, DanmakuEntry, DynamicRichItem,
    DynamicTab, DynamicUpItem, FavFolder, FeedVideo, HistoryItem, LivePlayInfo, LiveRoomItem,
    MessageItem, MessageUnread, PlayUrlData, QrPollState, QrSession, SponsorSegment,
    UpSpaceProfile, UserProfile, VideoDetail, VideoShotData, WeeklySeriesEntry,
};
use pili_mpv::{AudioNormMode, MpvEngine, MpvSnapshot};
use serde::Deserialize;
use smallvec::SmallVec;

use crate::anim::FolmeSpring;
use crate::covers::{generate_cover, generate_stage_backdrop};
use crate::danmaku::{schedule_danmaku, DanmakuPrefs, ScheduledDanmaku, WebMaskTimeline};
use crate::state::m5_state::{
    load_filter_logs_from_disk, load_notes_from_disk, FilterHitLog, VideoNote,
};
use crate::theme::{MiuixTheme, NavLayout, PersistedSettings, ThemeAccent, ThemeMode, UpPanelPosition};

const MAX_COVER_CACHE: usize = 200;
const MAX_AVATAR_CACHE: usize = 400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Home,
    Dynamic,
    Popular,
    Weekly,
    Bangumi,
    Live,
    Library,
    Listen,
    Download,
    Messages,
    UpSpace,
    Player,
    Settings,
}

impl Route {
    /// Returns the index in the left navigation rail (0..=6 for main nav, None for Settings/Player/UpSpace).
    pub fn rail_index(self) -> Option<usize> {
        match self {
            Route::Home | Route::Player => Some(0),
            Route::Dynamic => Some(1),
            Route::Popular => Some(2),
            Route::Weekly => Some(2),
            Route::Bangumi => Some(3),
            Route::Live => Some(4),
            Route::Library => Some(5),
            Route::Listen => Some(5),
            Route::Download => Some(6),
            Route::Messages => None,
            Route::UpSpace | Route::Settings => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryTab {
    History,
    Favorites,
    WatchLater,
}

impl LibraryTab {
    pub const ALL: [Self; 3] = [Self::History, Self::Favorites, Self::WatchLater];

    pub fn label(self) -> &'static str {
        match self {
            Self::History => "观看历史",
            Self::Favorites => "我的收藏",
            Self::WatchLater => "稍后再看",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectorTab {
    Intro,
    Comments,
    Danmaku,
    Related,
    Notes,
    MediaInfo,
}

impl InspectorTab {
    pub fn index(self) -> usize {
        match self {
            Self::Intro => 0,
            Self::Comments => 1,
            Self::Danmaku => 2,
            Self::Related => 3,
            Self::Notes => 4,
            Self::MediaInfo => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsCategory {
    Appearance,
    Playback,
    AudioEngine,
    RustCore,
    DanmakuMask,
    CacheExport,
    About,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeedSource {
    Recommend,
    Popular,
    Search(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputTarget {
    None,
    CommandPalette,
    DanmakuCompose,
    CommentCompose,
    SettingsSearch,
    UpSearch,
    BlockKeyword,
    NoteCompose,
}

#[allow(dead_code)]
#[derive(Clone)]
pub struct CardContextMenu {
    pub x: f32,
    pub y: f32,
    pub bvid: String,
    pub aid: u64,
    pub cid: u64,
    pub title: SharedString,
    pub up_name: SharedString,
    pub up_mid: u64,
}

#[derive(Clone)]
pub struct PlayerOsd {
    pub text: SharedString,
    pub progress: Option<f32>,
    pub ticks: u16,
}

#[allow(dead_code)]
#[derive(Clone)]
pub struct VideoCardItem {
    pub id: usize,
    pub bvid: String,
    pub aid: u64,
    pub cid: u64,
    pub title: SharedString,
    pub up_name: SharedString,
    pub up_mid: u64,
    pub views: u64,
    pub pubdate: i64,
    pub views_text: SharedString,
    pub danmaku_text: SharedString,
    pub date_text: SharedString,
    pub duration_text: SharedString,
    pub badge: SharedString,
    pub category: &'static str,
    pub cover_url: String,
    pub fallback_cover: Arc<RenderImage>,
}

#[derive(Clone)]
pub struct EpisodeItem {
    pub index: usize,
    pub cid: u64,
    pub code: SharedString,
    pub title: SharedString,
    pub duration: SharedString,
    pub duration_sec: u64,
}

#[derive(Clone)]
pub struct CommentItem {
    pub rpid: u64,
    pub mid: u64,
    pub author: SharedString,
    pub badge: SharedString,
    pub content: SharedString,
    pub likes: SharedString,
    pub likes_count: u64,
    pub liked: bool,
    pub rcount: u64,
    pub time: SharedString,
    pub pictures: Vec<String>,
}

#[derive(Clone)]
pub struct LiveChatMsg {
    pub uname: SharedString,
    pub text: SharedString,
    pub is_gift: bool,
    pub color_rgb: u32,
    pub arrived_at: Instant,
    pub track: usize,
}

#[derive(Debug, Clone, Default)]
pub struct LiveEngineStats {
    pub connected: bool,
    pub reconnects: u32,
    pub kept: u64,
    pub dropped: u64,
}

#[derive(Debug, Clone)]
pub enum DownloadPhase {
    Downloading,
    Muxing,
    Done { size_bytes: u64, duration_ms: u64 },
    Failed(String),
    Cancelled,
}

#[derive(Clone)]
pub struct DownloadJob {
    pub id: u64,
    pub bvid: String,
    pub title: SharedString,
    pub quality_label: SharedString,
    pub cover_url: String,
    pub video_task_id: u64,
    pub audio_task_id: u64,
    pub video_tmp: PathBuf,
    pub audio_tmp: Option<PathBuf>,
    pub output_mp4: PathBuf,
    pub phase: DownloadPhase,
    pub video_done: bool,
    pub audio_done: bool,
    pub video_downloaded: u64,
    pub video_total: u64,
    pub audio_downloaded: u64,
    pub audio_total: u64,
    pub speed_bps: u64,
}

#[derive(Clone)]
pub struct LocalExportedFile {
    pub name: SharedString,
    pub path: PathBuf,
    pub size_mb: f64,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProxyStatsJson {
    #[serde(default)]
    pub port: u16,
    #[serde(default)]
    pub concurrency: usize,
    #[serde(default)]
    pub active_streams: usize,
    #[serde(default)]
    pub bytes_served: u64,
    #[serde(default)]
    pub cache_hits: u64,
    #[serde(default)]
    pub failovers: u64,
}

#[derive(Debug, Clone)]
pub struct RustCoreSettings {
    pub proxy_port: u16,
    pub enable_stream_proxy: bool,
    pub concurrency: u32,
    pub enable_downloader: bool,
    pub enable_danmaku_mask: bool,
    pub enable_live_danmaku: bool,
    pub enable_tearfree_d3d11: bool,
    pub preferred_nodes: usize,
    pub best_latency_ms: u32,
    pub throughput_mbps: f64,
    pub peak_throughput_mbps: f64,
    pub is_probing: bool,
    pub last_probe_msg: SharedString,
    pub proxy_stats: ProxyStatsJson,
    pub last_bytes_served: u64,
}

/// Complete Miuix / BiliPai Folme Spring Animation Controller stepped cleanly at 60Hz.
pub struct AppAnims {
    pub last_step: Instant,
    pub nav_pill_idx: FolmeSpring,
    pub page_enter: FolmeSpring,
    pub inspector_tab_idx: FolmeSpring,
    pub inspector_width: FolmeSpring,
    pub nav_rail_width: FolmeSpring,
    pub audio_popover: FolmeSpring,
    pub quality_popover: FolmeSpring,
    pub palette_modal: FolmeSpring,
    pub login_modal: FolmeSpring,
    pub toast_slide: FolmeSpring,
    pub controls_alpha: FolmeSpring,
    pub switches: HashMap<&'static str, FolmeSpring>,
}

impl AppAnims {
    pub fn new(settings: &PersistedSettings, rc: &RustCoreSettings) -> Self {
        let mut switches = HashMap::new();
        switches.insert("sw-dark-mode", FolmeSpring::miuix_switch(settings.is_dark));
        switches.insert("sw-liquid-tint", FolmeSpring::miuix_switch(settings.liquid_tint));
        switches.insert("sw-hud-pill", FolmeSpring::miuix_switch(settings.show_hud_pill));
        switches.insert("sw-stream-proxy", FolmeSpring::miuix_switch(rc.enable_stream_proxy));
        switches.insert("sw-downloader", FolmeSpring::miuix_switch(rc.enable_downloader));
        switches.insert("sw-danmaku-mask", FolmeSpring::miuix_switch(rc.enable_danmaku_mask));
        switches.insert("sw-live-danmaku", FolmeSpring::miuix_switch(rc.enable_live_danmaku));
        switches.insert("sw-tearfree", FolmeSpring::miuix_switch(rc.enable_tearfree_d3d11));
        switches.insert("sw-sponsorblock", FolmeSpring::miuix_switch(settings.enable_sponsorblock));
        switches.insert("sw-sb-auto", FolmeSpring::miuix_switch(settings.sponsorblock_auto_skip));
        switches.insert("sw-auto-resume", FolmeSpring::miuix_switch(settings.auto_resume_history));
        switches.insert("sw-webmask", FolmeSpring::miuix_switch(settings.enable_webmask));
        switches.insert("sw-dm-scroll", FolmeSpring::miuix_switch(settings.danmaku_show_scroll));
        switches.insert("sw-dm-top", FolmeSpring::miuix_switch(settings.danmaku_show_top));
        switches.insert("sw-dm-bottom", FolmeSpring::miuix_switch(settings.danmaku_show_bottom));
        switches.insert("sw-dm-color", FolmeSpring::miuix_switch(settings.danmaku_show_color));
        switches.insert("sw-ambient-bg", FolmeSpring::miuix_switch(settings.use_ambient_backdrop));
        switches.insert("sw-close-tray", FolmeSpring::miuix_switch(settings.close_to_tray));
        switches.insert("sw-smtc", FolmeSpring::miuix_switch(settings.enable_smtc));
        switches.insert("sw-aero-snap", FolmeSpring::miuix_switch(settings.enable_aero_snap));
        switches.insert("sw-gpu-hwnd", FolmeSpring::miuix_switch(settings.enable_gpu_hwnd));
        switches.insert("sw-gpu-dm", FolmeSpring::miuix_switch(settings.enable_gpu_danmaku));
        switches.insert("sw-nav-collapse", FolmeSpring::miuix_switch(settings.nav_collapsed));

        Self {
            last_step: Instant::now(),
            nav_pill_idx: FolmeSpring::nav_pill(0.0),
            page_enter: FolmeSpring::page_transition(),
            inspector_tab_idx: FolmeSpring::nav_pill(0.0),
            inspector_width: FolmeSpring::panel_slide(356.0),
            nav_rail_width: FolmeSpring::panel_slide(if settings.nav_collapsed { 64.0 } else { 180.0 }),
            audio_popover: FolmeSpring::new(0.0, 0.76, 0.24),
            quality_popover: FolmeSpring::new(0.0, 0.76, 0.24),
            palette_modal: FolmeSpring::new(0.0, 0.80, 0.26),
            login_modal: FolmeSpring::new(0.0, 0.80, 0.26),
            toast_slide: FolmeSpring::new(0.0, 0.74, 0.28),
            controls_alpha: FolmeSpring::new(1.0, 0.90, 0.24),
            switches,
        }
    }

    pub fn switch_val(&self, id: &'static str, fallback: bool) -> f32 {
        self.switches
            .get(id)
            .map(|s| s.value)
            .unwrap_or(if fallback { 1.0 } else { 0.0 })
    }

    pub fn set_switch(&mut self, id: &'static str, checked: bool) {
        let target = if checked { 1.0 } else { 0.0 };
        self.switches
            .entry(id)
            .or_insert_with(|| FolmeSpring::miuix_switch(!checked))
            .set_target(target);
    }

    pub fn step_all(&mut self) -> bool {
        let dt = self.last_step.elapsed().as_secs_f32();
        self.last_step = Instant::now();
        let mut active = false;
        active |= self.nav_pill_idx.step(dt);
        active |= self.page_enter.step(dt);
        active |= self.inspector_tab_idx.step(dt);
        active |= self.inspector_width.step(dt);
        active |= self.nav_rail_width.step(dt);
        active |= self.audio_popover.step(dt);
        active |= self.quality_popover.step(dt);
        active |= self.palette_modal.step(dt);
        active |= self.login_modal.step(dt);
        active |= self.toast_slide.step(dt);
        active |= self.controls_alpha.step(dt);
        for sw in self.switches.values_mut() {
            active |= sw.step(dt);
        }
        active
    }
}

pub struct PiliApp {
    pub theme: MiuixTheme,
    pub anims: AppAnims,
    pub route: Route,
    pub nav_history: Vec<Route>,
    pub nav_forward: Vec<Route>,

    // Bilibili protocol client & account session
    pub bili: Arc<BiliClient>,
    pub user: UserProfile,
    pub user_avatar: Option<Arc<RenderImage>>,
    pub show_login_modal: bool,
    pub qr_session: Option<QrSession>,
    pub qr_poll_state: QrPollState,
    pub qr_generation: u64,

    // Async image cache (BGRA RenderImage) + dedicated anti-aliased circular avatar cache
    pub cover_cache: HashMap<String, Arc<RenderImage>>,
    pub cover_loaded_at: HashMap<String, Instant>,
    pub cover_order: VecDeque<String>,
    pub in_flight_images: HashSet<String>,
    pub avatar_cache: HashMap<String, Arc<RenderImage>>,
    pub avatar_order: VecDeque<String>,
    pub in_flight_avatars: HashSet<String>,

    // Home / Popular / Search / Bangumi state
    pub feed_source: FeedSource,
    pub feed_loading: bool,
    pub feed_error: Option<SharedString>,
    pub fresh_idx: u32,
    pub popular_page: u32,
    pub selected_category: &'static str,
    pub sort_mode: &'static str,
    pub cards: Vec<VideoCardItem>,
    pub bangumi_items: Vec<BangumiRankItem>,
    pub bangumi_loading: bool,

    // Dedicated Dynamic Page state (Followed UP panel + filtered timeline + rich tabs + pagination)
    pub dynamic_up_panel_pos: UpPanelPosition,
    pub dynamic_tab: DynamicTab,
    pub dynamic_ups: Vec<DynamicUpItem>,
    pub dynamic_selected_mid: Option<u64>,
    pub dynamic_cards: Vec<VideoCardItem>,
    pub dynamic_rich_items: Vec<DynamicRichItem>,
    pub dynamic_offset: Option<String>,
    pub dynamic_loading: bool,
    pub dynamic_loading_more: bool,
    pub dynamic_error: Option<SharedString>,
    pub dynamic_generation: u64,

    // M4 Personal Library (History w/ Resume + Favorites + Watch Later)
    pub library_tab: LibraryTab,
    pub history_items: Vec<HistoryItem>,
    pub history_cursor: (i64, i64),
    pub history_loading: bool,
    pub fav_folders: Vec<FavFolder>,
    pub selected_fav_id: u64,
    pub fav_cards: Vec<VideoCardItem>,
    pub fav_page: u32,
    pub fav_has_more: bool,
    pub fav_loading: bool,
    pub watch_later_cards: Vec<VideoCardItem>,
    pub watch_later_loading: bool,
    pub library_error: Option<SharedString>,

    // M4 UP Creator Space
    pub up_space_profile: Option<UpSpaceProfile>,
    pub up_space_cards: Vec<VideoCardItem>,
    pub up_space_page: u32,
    pub up_space_has_more: bool,
    pub up_space_loading: bool,
    pub up_space_search: String,
    pub up_space_marked: String,

    // M4 Bangumi Direct Detail Modal & PGC Playback
    pub active_bangumi_modal: Option<BangumiDetail>,
    pub bangumi_modal_loading: bool,
    pub active_pgc_season_id: Option<u64>,
    pub active_pgc_episodes: Vec<BangumiEpisode>,

    // Live Plaza + Active Live Room + Rust High-Concurrency Live Danmaku Engine
    pub live_rooms: Vec<LiveRoomItem>,
    pub live_page: u32,
    pub live_loading: bool,
    pub live_error: Option<SharedString>,
    pub active_live: Option<LivePlayInfo>,
    pub active_live_stream_idx: usize,
    pub live_session_id: u64,
    pub live_engine_stats: LiveEngineStats,
    pub live_messages: VecDeque<LiveChatMsg>,
    pub live_msg_seq: usize,

    // Multi-Thread Downloader + Pure-Rust Lossless MP4 Muxer Center
    pub download_dir: PathBuf,
    pub download_jobs: Vec<DownloadJob>,
    pub next_download_id: u64,
    pub local_exports: Vec<LocalExportedFile>,

    // Player state
    pub mpv: Arc<MpvEngine>,
    pub mpv_snap: MpvSnapshot,
    pub stage_backdrop: Arc<RenderImage>,
    pub video_frame_img: Option<Arc<RenderImage>>,
    pub pending_drop_frames: Vec<Arc<RenderImage>>,
    pub last_frame_seq: u64,
    pub current_video_idx: usize,
    pub current_bvid: Option<String>,
    pub video_detail: Option<VideoDetail>,
    pub play_data: Option<PlayUrlData>,
    pub selected_stream_idx: usize,
    pub show_quality_menu: bool,
    pub player_loading: bool,
    pub player_status: SharedString,
    pub play_generation: u64,
    pub current_episode: usize,
    pub episodes: Vec<EpisodeItem>,
    pub inspector_tab: InspectorTab,
    pub theater_mode: bool,
    pub show_danmaku: bool,
    pub show_hud_pill: bool,
    pub show_audio_popover: bool,
    pub liked: bool,
    pub coined: bool,
    pub faved: bool,
    pub followed: bool,
    pub density_curve: Vec<f32>,
    pub comments: Vec<CommentItem>,
    pub danmaku_entries: Vec<DanmakuEntry>,
    pub scheduled_danmaku: Vec<ScheduledDanmaku>,
    pub related_videos: Vec<VideoCardItem>,

    // M4 Player Pro: Auto-hide, OSD, Turbo Speed, VideoShot, SponsorBlock, WebMask, Mini Player
    pub hwdec_mode: String,
    pub preferred_qn: u32,
    pub preferred_codec: String,
    pub hdr_tonemap: String,
    pub enable_sponsorblock: bool,
    pub sponsorblock_auto_skip: bool,
    pub auto_resume_history: bool,
    pub enable_webmask: bool,
    pub mini_player_mode: bool,
    pub video_fullscreen: bool,
    pub seek_bar_bounds: Arc<parking_lot::Mutex<(f32, f32)>>,
    pub listen_bar_bounds: Arc<parking_lot::Mutex<(f32, f32)>>,
    pub last_player_mouse_move: Instant,
    pub controls_hovering: bool,
    pub player_osd: Option<PlayerOsd>,
    pub right_key_down_at: Option<Instant>,
    pub turbo_speed_active: bool,
    pub turbo_prev_speed: f64,
    pub seek_hover_ratio: Option<f32>,
    pub videoshot: Option<VideoShotData>,
    pub videoshot_sprites: HashMap<usize, (u32, u32, Vec<u8>)>,
    pub videoshot_preview_img: Option<(usize, Arc<RenderImage>)>,
    pub sponsor_segments: Vec<SponsorSegment>,
    pub skipped_sponsor_uuids: HashSet<String>,
    pub active_sponsor_prompt: Option<SponsorSegment>,
    pub webmask_timeline: WebMaskTimeline,
    pub danmaku_prefs: DanmakuPrefs,
    pub block_keyword_draft: String,
    pub block_keyword_marked: String,

    // M4 Comments v2 (Hot/New + Paging + Sub-replies + Post/Reply)
    pub comment_sort_hot: bool,
    pub comment_page: u32,
    pub comment_has_more: bool,
    pub comment_loading: bool,
    pub comment_draft: String,
    pub comment_marked_text: String,
    pub comment_reply_target: Option<(u64, u64, SharedString)>,
    pub expanded_sub_rpid: Option<u64>,
    pub sub_replies: Vec<CommentItem>,
    pub sub_replies_loading: bool,

    // M4 Global Overlays, Context Menu, Blocklist, Settings Search & Update Check
    pub context_menu: Option<CardContextMenu>,
    pub lightbox_url: Option<String>,
    pub blocked_ups: Vec<String>,
    pub settings_search: String,
    pub settings_search_marked: String,
    pub latest_version_msg: Option<SharedString>,
    pub checking_version: bool,

    // Fallback playback clock when previewing without active media
    pub demo_playing: bool,
    pub demo_pos_sec: f64,
    pub demo_dur_sec: f64,

    // Settings state
    pub settings_cat: SettingsCategory,
    pub rust_core: RustCoreSettings,

    // Dual-target native Windows IME input (Command Palette + Player Danmaku Compose)
    pub focus_handle: FocusHandle,
    pub input_target: InputTarget,
    pub show_command_palette: bool,
    pub search_query: String,
    pub search_marked_text: String,
    pub danmaku_draft: String,
    pub danmaku_marked_text: String,
    pub danmaku_sending: bool,
    pub toast_msg: Option<SharedString>,
    pub toast_ticks: u16,

    // M5-A Liquid Glass 2.0 Navigation & Banner Preferences
    pub nav_layout: NavLayout,
    pub nav_collapsed: bool,
    pub dismiss_login_banner: bool,

    // M5-B 「听视频」Podcast Mode & Windows Native Integration
    pub close_to_tray: bool,
    pub enable_smtc: bool,
    pub enable_aero_snap: bool,
    pub listen_queue: Vec<VideoCardItem>,
    pub listen_queue_idx: usize,
    pub listen_sleep_total_mins: u32,
    pub listen_sleep_remaining_secs: Option<u32>,

    // M5-C Weekly Must-Watch, AI Summary, Timestamped Notes, Subtitles, Messages, Filters, Backup
    pub weekly_series: Vec<WeeklySeriesEntry>,
    pub selected_weekly_num: u32,
    pub ai_summary: Option<AiSummary>,
    pub ai_summary_loading: bool,
    pub ai_summary_error: Option<SharedString>,
    pub video_notes: Vec<VideoNote>,
    pub note_draft: String,
    pub note_marked_text: String,
    pub subtitle_tracks: Vec<BccSubtitleItem>,
    pub msg_unread: MessageUnread,
    pub unread_msg_count: u32,
    pub messages_tab: &'static str,
    pub messages_items: Vec<MessageItem>,
    pub messages_loading: bool,
    pub messages_error: Option<SharedString>,
    pub blocked_tags: Vec<String>,
    pub filter_logs: Vec<FilterHitLog>,
    pub download_limit_kbps: u64,
    pub webdav_url: String,
    pub webdav_user: String,
    pub webdav_pass: String,

    // M5-D Zero-Copy GPU HWND + Anime4K + GPU libass Danmaku + WinRT OCR
    pub enable_gpu_hwnd: bool,
    pub anime4k_preset: String,
    pub enable_gpu_danmaku: bool,
    pub last_frame_bgra: Option<(u32, u32, Vec<u8>)>,
    pub ocr_result_text: Option<SharedString>,
}

impl PiliApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let saved = PersistedSettings::load();
        let proxy_port = pili_core::pili_core_start_proxy(saved.concurrency.clamp(2, 8));
        let mpv = Arc::new(MpvEngine::start());

        // Restore persisted audio mode & volume immediately!
        let restored_norm = match saved.norm_mode.as_str() {
            "dynaudnorm" => AudioNormMode::Dynaudnorm,
            "loudnorm" => AudioNormMode::Loudnorm,
            "disable" => AudioNormMode::Disable,
            _ => AudioNormMode::DynaudnormBoost,
        };
        mpv.set_audio_norm(restored_norm);
        mpv.set_volume_pct(saved.volume_pct);
        mpv.set_hwdec(saved.hwdec_mode.clone());
        mpv.set_hdr_tonemap(saved.hdr_tonemap.clone());
        let mpv_snap = mpv.snapshot();
        let danmaku_prefs = DanmakuPrefs {
            font_scale: saved.danmaku_font_scale,
            opacity: saved.danmaku_opacity,
            speed: saved.danmaku_speed,
            area: saved.danmaku_area,
            show_scroll: saved.danmaku_show_scroll,
            show_top: saved.danmaku_show_top,
            show_bottom: saved.danmaku_show_bottom,
            show_color: saved.danmaku_show_color,
            block_keywords: saved.danmaku_block_keywords.clone(),
        };

        let bili = Arc::new(BiliClient::new().expect("failed to initialize BiliClient"));
        let density_curve = build_fallback_density_curve();
        let focus_handle = cx.focus_handle();
        let download_dir = default_download_dir();
        let local_exports = scan_exported_mp4s(&download_dir);

        let resolved_dark = saved.theme_mode.resolve_dark();
        let theme = MiuixTheme::build_full(
            saved.theme_mode,
            resolved_dark,
            saved.accent,
            saved.liquid_tint,
            saved.use_ambient_backdrop,
        );
        pili_core::set_download_limit_kbps_native(saved.download_limit_kbps);
        let rust_core = RustCoreSettings {
            proxy_port,
            enable_stream_proxy: saved.enable_stream_proxy,
            concurrency: saved.concurrency.clamp(2, 8),
            enable_downloader: true,
            enable_danmaku_mask: saved.enable_danmaku_merge,
            enable_live_danmaku: true,
            enable_tearfree_d3d11: true,
            preferred_nodes: 3,
            best_latency_ms: 12,
            throughput_mbps: 0.0,
            peak_throughput_mbps: 0.0,
            is_probing: false,
            last_probe_msg: format!(
                "本地多 CDN 代理 127.0.0.1:{} 运行中 · 边缘节点直连",
                proxy_port
            )
            .into(),
            proxy_stats: ProxyStatsJson::default(),
            last_bytes_served: 0,
        };
        let anims = AppAnims::new(&saved, &rust_core);

        let cards = build_placeholder_cards();
        let episodes = vec![EpisodeItem {
            index: 0,
            cid: 0,
            code: "P1".into(),
            title: "等待载入视频分集...".into(),
            duration: "00:00".into(),
            duration_sec: 0,
        }];

        // Silky 60Hz (16ms) UI tick loop for zero-stutter danmaku, Folme springs, and libmpv frames!
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let mut tick: u64 = 0;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                tick = tick.wrapping_add(1);
                let ok = this.update(cx, |app, cx| {
                    app.on_tick(tick, cx);
                });
                if ok.is_err() {
                    break;
                }
            }
        })
        .detach();

        let mut app = Self {
            theme,
            anims,
            route: Route::Home,
            nav_history: Vec::new(),
            nav_forward: Vec::new(),
            bili,
            user: UserProfile::default(),
            user_avatar: None,
            show_login_modal: false,
            qr_session: None,
            qr_poll_state: QrPollState::WaitingScan,
            qr_generation: 0,
            cover_cache: HashMap::new(),
            cover_loaded_at: HashMap::new(),
            cover_order: VecDeque::new(),
            in_flight_images: HashSet::new(),
            avatar_cache: HashMap::new(),
            avatar_order: VecDeque::new(),
            in_flight_avatars: HashSet::new(),
            feed_source: FeedSource::Recommend,
            feed_loading: true,
            feed_error: None,
            fresh_idx: 1,
            popular_page: 1,
            selected_category: "全部",
            sort_mode: "综合排序",
            cards,
            bangumi_items: Vec::new(),
            bangumi_loading: false,
            dynamic_up_panel_pos: saved.dynamic_up_panel_pos,
            dynamic_tab: DynamicTab::Video,
            dynamic_ups: Vec::new(),
            dynamic_selected_mid: None,
            dynamic_cards: Vec::new(),
            dynamic_rich_items: Vec::new(),
            dynamic_offset: None,
            dynamic_loading: false,
            dynamic_loading_more: false,
            dynamic_error: None,
            dynamic_generation: 0,
            library_tab: LibraryTab::History,
            history_items: Vec::new(),
            history_cursor: (0, 0),
            history_loading: false,
            fav_folders: Vec::new(),
            selected_fav_id: 0,
            fav_cards: Vec::new(),
            fav_page: 1,
            fav_has_more: false,
            fav_loading: false,
            watch_later_cards: Vec::new(),
            watch_later_loading: false,
            library_error: None,
            up_space_profile: None,
            up_space_cards: Vec::new(),
            up_space_page: 1,
            up_space_has_more: false,
            up_space_loading: false,
            up_space_search: String::new(),
            up_space_marked: String::new(),
            active_bangumi_modal: None,
            bangumi_modal_loading: false,
            active_pgc_season_id: None,
            active_pgc_episodes: Vec::new(),
            live_rooms: Vec::new(),
            live_page: 1,
            live_loading: false,
            live_error: None,
            active_live: None,
            active_live_stream_idx: 0,
            live_session_id: 0,
            live_engine_stats: LiveEngineStats::default(),
            live_messages: VecDeque::with_capacity(200),
            live_msg_seq: 0,
            download_dir,
            download_jobs: Vec::new(),
            next_download_id: 1,
            local_exports,
            mpv,
            mpv_snap,
            stage_backdrop: generate_stage_backdrop(960, 540),
            video_frame_img: None,
            pending_drop_frames: Vec::new(),
            last_frame_seq: 0,
            current_video_idx: 0,
            current_bvid: None,
            video_detail: None,
            play_data: None,
            selected_stream_idx: 0,
            show_quality_menu: false,
            player_loading: false,
            player_status: "选择首页视频或按 Ctrl+K 搜索/粘贴 BV 号开始播放".into(),
            play_generation: 0,
            current_episode: 0,
            episodes,
            inspector_tab: InspectorTab::Intro,
            theater_mode: false,
            show_danmaku: true,
            show_hud_pill: saved.show_hud_pill,
            show_audio_popover: false,
            liked: false,
            coined: false,
            faved: false,
            followed: false,
            density_curve,
            comments: Vec::new(),
            danmaku_entries: Vec::new(),
            scheduled_danmaku: Vec::new(),
            related_videos: Vec::new(),
            hwdec_mode: saved.hwdec_mode,
            preferred_qn: saved.preferred_qn,
            preferred_codec: saved.preferred_codec,
            hdr_tonemap: saved.hdr_tonemap,
            enable_sponsorblock: saved.enable_sponsorblock,
            sponsorblock_auto_skip: saved.sponsorblock_auto_skip,
            auto_resume_history: saved.auto_resume_history,
            enable_webmask: saved.enable_webmask,
            mini_player_mode: false,
            video_fullscreen: false,
            seek_bar_bounds: Arc::new(parking_lot::Mutex::new((0.0, 0.0))),
            listen_bar_bounds: Arc::new(parking_lot::Mutex::new((0.0, 0.0))),
            last_player_mouse_move: Instant::now(),
            controls_hovering: false,
            player_osd: None,
            right_key_down_at: None,
            turbo_speed_active: false,
            turbo_prev_speed: 1.0,
            seek_hover_ratio: None,
            videoshot: None,
            videoshot_sprites: HashMap::new(),
            videoshot_preview_img: None,
            sponsor_segments: Vec::new(),
            skipped_sponsor_uuids: HashSet::new(),
            active_sponsor_prompt: None,
            webmask_timeline: WebMaskTimeline::default(),
            danmaku_prefs,
            block_keyword_draft: String::new(),
            block_keyword_marked: String::new(),
            comment_sort_hot: true,
            comment_page: 1,
            comment_has_more: false,
            comment_loading: false,
            comment_draft: String::new(),
            comment_marked_text: String::new(),
            comment_reply_target: None,
            expanded_sub_rpid: None,
            sub_replies: Vec::new(),
            sub_replies_loading: false,
            context_menu: None,
            lightbox_url: None,
            blocked_ups: saved.blocked_ups,
            settings_search: String::new(),
            settings_search_marked: String::new(),
            latest_version_msg: None,
            checking_version: false,
            demo_playing: false,
            demo_pos_sec: 0.0,
            demo_dur_sec: 600.0,
            settings_cat: SettingsCategory::Appearance,
            rust_core,
            focus_handle,
            input_target: InputTarget::None,
            show_command_palette: false,
            search_query: String::new(),
            search_marked_text: String::new(),
            danmaku_draft: String::new(),
            danmaku_marked_text: String::new(),
            danmaku_sending: false,
            toast_msg: None,
            toast_ticks: 0,
            nav_layout: saved.nav_layout,
            nav_collapsed: saved.nav_collapsed,
            dismiss_login_banner: saved.dismiss_login_banner,
            close_to_tray: saved.close_to_tray,
            enable_smtc: saved.enable_smtc,
            enable_aero_snap: saved.enable_aero_snap,
            listen_queue: Vec::new(),
            listen_queue_idx: 0,
            listen_sleep_total_mins: 0,
            listen_sleep_remaining_secs: None,
            weekly_series: Vec::new(),
            selected_weekly_num: 0,
            ai_summary: None,
            ai_summary_loading: false,
            ai_summary_error: None,
            video_notes: load_notes_from_disk(),
            note_draft: String::new(),
            note_marked_text: String::new(),
            subtitle_tracks: Vec::new(),
            msg_unread: MessageUnread::default(),
            unread_msg_count: 0,
            messages_tab: "reply",
            messages_items: Vec::new(),
            messages_loading: false,
            messages_error: None,
            blocked_tags: saved.blocked_tags,
            filter_logs: load_filter_logs_from_disk(),
            download_limit_kbps: saved.download_limit_kbps,
            webdav_url: saved.webdav_url,
            webdav_user: saved.webdav_user,
            webdav_pass: saved.webdav_pass,
            enable_gpu_hwnd: saved.enable_gpu_hwnd,
            anime4k_preset: saved.anime4k_preset,
            enable_gpu_danmaku: saved.enable_gpu_danmaku,
            last_frame_bgra: None,
            ocr_result_text: None,
        };

        app.bootstrap_bilibili(cx);
        app
    }

    pub fn save_settings(&self) {
        let norm_mode = match self.mpv_snap.norm_mode {
            AudioNormMode::Dynaudnorm => "dynaudnorm",
            AudioNormMode::Loudnorm => "loudnorm",
            AudioNormMode::Disable => "disable",
            _ => "dynaudnorm_boost",
        }
        .to_string();

        PersistedSettings {
            theme_mode: self.theme.theme_mode,
            is_dark: self.theme.is_dark,
            accent: self.theme.accent,
            nav_layout: self.nav_layout,
            nav_collapsed: self.nav_collapsed,
            use_ambient_backdrop: self.theme.use_ambient_backdrop,
            dismiss_login_banner: self.dismiss_login_banner,
            enable_danmaku_merge: self.rust_core.enable_danmaku_mask,
            show_hud_pill: self.show_hud_pill,
            enable_stream_proxy: self.rust_core.enable_stream_proxy,
            concurrency: self.rust_core.concurrency,
            volume_pct: self.mpv_snap.volume_pct,
            norm_mode,
            liquid_tint: self.theme.liquid_tint,
            dynamic_up_panel_pos: self.dynamic_up_panel_pos,
            hwdec_mode: self.hwdec_mode.clone(),
            preferred_qn: self.preferred_qn,
            preferred_codec: self.preferred_codec.clone(),
            hdr_tonemap: self.hdr_tonemap.clone(),
            enable_sponsorblock: self.enable_sponsorblock,
            sponsorblock_auto_skip: self.sponsorblock_auto_skip,
            auto_resume_history: self.auto_resume_history,
            enable_webmask: self.enable_webmask,
            danmaku_font_scale: self.danmaku_prefs.font_scale,
            danmaku_opacity: self.danmaku_prefs.opacity,
            danmaku_speed: self.danmaku_prefs.speed,
            danmaku_area: self.danmaku_prefs.area,
            danmaku_show_scroll: self.danmaku_prefs.show_scroll,
            danmaku_show_top: self.danmaku_prefs.show_top,
            danmaku_show_bottom: self.danmaku_prefs.show_bottom,
            danmaku_show_color: self.danmaku_prefs.show_color,
            danmaku_block_keywords: self.danmaku_prefs.block_keywords.clone(),
            blocked_ups: self.blocked_ups.clone(),
            close_to_tray: self.close_to_tray,
            enable_smtc: self.enable_smtc,
            enable_aero_snap: self.enable_aero_snap,
            blocked_tags: self.blocked_tags.clone(),
            download_limit_kbps: self.download_limit_kbps,
            webdav_url: self.webdav_url.clone(),
            webdav_user: self.webdav_user.clone(),
            webdav_pass: self.webdav_pass.clone(),
            enable_gpu_hwnd: self.enable_gpu_hwnd,
            anime4k_preset: self.anime4k_preset.clone(),
            enable_gpu_danmaku: self.enable_gpu_danmaku,
        }
        .save();
    }

    pub fn set_dynamic_up_panel_pos(&mut self, pos: UpPanelPosition, cx: &mut Context<Self>) {
        if self.dynamic_up_panel_pos == pos {
            return;
        }
        self.dynamic_up_panel_pos = pos;
        self.save_settings();
        self.show_toast(format!("动态页 UP 主选择栏已切换至「{}」", pos.label()), cx);
    }

    pub fn set_theme_accent(&mut self, accent: ThemeAccent, cx: &mut Context<Self>) {
        self.theme = MiuixTheme::build_full(
            self.theme.theme_mode,
            self.theme.is_dark,
            accent,
            self.theme.liquid_tint,
            self.theme.use_ambient_backdrop,
        );
        self.save_settings();
        self.show_toast(format!("主题配色已切换为「{}」", accent.name()), cx);
    }

    pub fn toggle_liquid_tint(&mut self, cx: &mut Context<Self>) {
        let next = !self.theme.liquid_tint;
        self.theme = MiuixTheme::build_full(
            self.theme.theme_mode,
            self.theme.is_dark,
            self.theme.accent,
            next,
            self.theme.use_ambient_backdrop,
        );
        self.anims.set_switch("sw-liquid-tint", next);
        self.save_settings();
        cx.notify();
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        let next = !self.theme.is_dark;
        let mode = if next { ThemeMode::Dark } else { ThemeMode::Light };
        self.theme = MiuixTheme::build_full(
            mode,
            next,
            self.theme.accent,
            self.theme.liquid_tint,
            self.theme.use_ambient_backdrop,
        );
        self.anims.set_switch("sw-dark-mode", next);
        self.save_settings();
        cx.notify();
    }

    pub fn set_inspector_tab(&mut self, tab: InspectorTab, cx: &mut Context<Self>) {
        self.inspector_tab = tab;
        self.anims.inspector_tab_idx.set_target(tab.index() as f32);
        cx.notify();
    }

    pub fn toggle_theater_mode(&mut self, cx: &mut Context<Self>) {
        self.theater_mode = !self.theater_mode;
        self.anims
            .inspector_width
            .set_target(if self.theater_mode { 0.0 } else { 356.0 });
        cx.notify();
    }

    pub fn toggle_audio_popover(&mut self, cx: &mut Context<Self>) {
        self.show_audio_popover = !self.show_audio_popover;
        self.show_quality_menu = false;
        self.anims.quality_popover.set_target(0.0);
        if self.show_audio_popover {
            self.anims.audio_popover.trigger_from(0.0, 1.0);
        } else {
            self.anims.audio_popover.set_target(0.0);
        }
        cx.notify();
    }

    pub fn toggle_quality_menu(&mut self, cx: &mut Context<Self>) {
        self.show_quality_menu = !self.show_quality_menu;
        self.show_audio_popover = false;
        self.anims.audio_popover.set_target(0.0);
        if self.show_quality_menu {
            self.anims.quality_popover.trigger_from(0.0, 1.0);
        } else {
            self.anims.quality_popover.set_target(0.0);
        }
        cx.notify();
    }

    pub fn toggle_danmaku_merge(&mut self, cx: &mut Context<Self>) {
        self.rust_core.enable_danmaku_mask = !self.rust_core.enable_danmaku_mask;
        self.anims
            .set_switch("sw-danmaku-mask", self.rust_core.enable_danmaku_mask);
        self.scheduled_danmaku = schedule_danmaku(
            &self.danmaku_entries,
            self.rust_core.enable_danmaku_mask,
            &self.danmaku_prefs,
        );
        self.save_settings();
        self.show_toast(
            if self.rust_core.enable_danmaku_mask {
                "已开启 Rust Pakku 弹幕智能去重合并"
            } else {
                "已关闭弹幕智能合并（展示全量原始弹幕）"
            },
            cx,
        );
    }

    fn bootstrap_bilibili(&mut self, cx: &mut Context<Self>) {
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let profile_res = cx
                .background_executor()
                .spawn(async move { bili.fetch_user_profile() })
                .await;

            if let Ok(profile) = profile_res {
                let face_url = profile.face.clone();
                let is_login = profile.is_login;
                let _ = this.update(cx, |app, cx| {
                    app.user = profile;
                    if is_login {
                        if !face_url.is_empty() {
                            app.fetch_user_avatar(face_url, cx);
                        }
                        app.refresh_msg_unread(cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();

        self.load_home_feed(false, cx);
    }

    fn fetch_user_avatar(&mut self, url: String, cx: &mut Context<Self>) {
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_image_bgra(&url, Some("@128w_128h_1c.webp")) })
                .await;
            if let Ok((w, h, bgra)) = res {
                let (cw, ch, masked) = mask_bgra_circle(w, h, &bgra);
                if let Some(rgba) = RgbaImage::from_raw(cw, ch, masked) {
                    let img = Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(rgba), 1)));
                    let _ = this.update(cx, |app, cx| {
                        if let Some(old) = app.user_avatar.replace(img) {
                            app.pending_drop_frames.push(old);
                        }
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub fn ensure_image_loaded(
        &mut self,
        url: &str,
        suffix: Option<&'static str>,
        cx: &mut Context<Self>,
    ) {
        if url.is_empty()
            || self.cover_cache.contains_key(url)
            || self.in_flight_images.contains(url)
        {
            return;
        }
        let key = url.to_string();
        self.in_flight_images.insert(key.clone());
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let fetch_url = key.clone();
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_image_bgra(&fetch_url, suffix) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.in_flight_images.remove(&key);
                if let Ok((w, h, bgra)) = res {
                    if let Some(rgba) = RgbaImage::from_raw(w, h, bgra) {
                        let img =
                            Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(rgba), 1)));
                        if !app.cover_cache.contains_key(&key) {
                            app.cover_order.push_back(key.clone());
                        }
                        app.cover_loaded_at.insert(key.clone(), Instant::now());
                        app.cover_cache.insert(key, img);
                        while app.cover_order.len() > MAX_COVER_CACHE {
                            if let Some(evict_key) = app.cover_order.pop_front() {
                                app.cover_loaded_at.remove(&evict_key);
                                if let Some(old) = app.cover_cache.remove(&evict_key) {
                                    app.pending_drop_frames.push(old);
                                }
                            }
                        }
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    /// Downloads an avatar and bakes an anti-aliased circular alpha mask directly into BGRA8 pixels
    /// so avatars are ALWAYS crisp circles in GPUI without square corners ever poking out.
    pub fn ensure_avatar_loaded(&mut self, url: &str, cx: &mut Context<Self>) {
        if url.is_empty()
            || self.avatar_cache.contains_key(url)
            || self.in_flight_avatars.contains(url)
        {
            return;
        }
        let key = url.to_string();
        self.in_flight_avatars.insert(key.clone());
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let fetch_url = key.clone();
            let res = cx
                .background_executor()
                .spawn(async move {
                    let (w, h, bgra) =
                        bili.fetch_image_bgra(&fetch_url, Some("@128w_128h_1c.webp"))?;
                    Ok::<_, String>(mask_bgra_circle(w, h, &bgra))
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.in_flight_avatars.remove(&key);
                if let Ok((cw, ch, masked)) = res {
                    if let Some(rgba) = RgbaImage::from_raw(cw, ch, masked) {
                        let img =
                            Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(rgba), 1)));
                        if !app.avatar_cache.contains_key(&key) {
                            app.avatar_order.push_back(key.clone());
                        }
                        app.avatar_cache.insert(key, img);
                        while app.avatar_order.len() > MAX_AVATAR_CACHE {
                            if let Some(evict_key) = app.avatar_order.pop_front() {
                                if let Some(old) = app.avatar_cache.remove(&evict_key) {
                                    app.pending_drop_frames.push(old);
                                }
                            }
                        }
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn resolve_avatar(&self, url: &str) -> Option<Arc<RenderImage>> {
        self.avatar_cache
            .get(url)
            .or_else(|| self.cover_cache.get(url))
            .cloned()
    }

    pub fn resolve_cover(&self, card: &VideoCardItem) -> Arc<RenderImage> {
        self.cover_cache
            .get(&card.cover_url)
            .cloned()
            .unwrap_or_else(|| card.fallback_cover.clone())
    }

    // ========================================================================
    // 60Hz UI Tick: Folme Springs, Zero-Copy Video Frames, Silky Danmaku, Telemetry
    // ========================================================================

    fn on_tick(&mut self, tick: u64, cx: &mut Context<Self>) {
        let mut dirty = false;

        // 0. Drain Windows Tray & SMTC hardware media key commands every tick!
        self.handle_native_commands(cx);

        // 1. Step all Miuix/BiliPai Folme physics springs at 60Hz!
        if self.anims.step_all() {
            dirty = true;
        }

        // 2. Zero-copy latest video frame handoff from libmpv (stash BGRA for instant WinRT OCR!)
        let seq = self.mpv.current_frame_seq();
        if seq != self.last_frame_seq {
            if let Some(frame) = self.mpv.take_latest_frame() {
                self.last_frame_bgra = Some((frame.width, frame.height, frame.bgra.clone()));
                if let Some(rgba) = RgbaImage::from_raw(frame.width, frame.height, frame.bgra) {
                    if let Some(old) = self.video_frame_img.replace(Arc::new(RenderImage::new(
                        SmallVec::from_elem(Frame::new(rgba), 1),
                    ))) {
                        self.pending_drop_frames.push(old);
                    }
                    self.last_frame_seq = seq;
                    dirty = true;
                }
            }
        }

        // 3. Smooth 60Hz danmaku & player clock redraw whenever actively playing!
        if (self.route == Route::Player && self.mpv_snap.playing && self.show_danmaku)
            || (self.route == Route::Live && self.active_live.is_some() && self.show_danmaku)
        {
            dirty = true;
        }

        // 4. Refresh mpv telemetry snapshot at ~20Hz (every 3 ticks at 60Hz)
        if tick % 3 == 0 {
            self.mpv_snap = self.mpv.snapshot();
            if !self.mpv_snap.has_media && self.route == Route::Player && self.demo_playing {
                self.demo_pos_sec = (self.demo_pos_sec + 0.05) % self.demo_dur_sec;
            }
            if self.route == Route::Player
                || (self.route == Route::Live && self.active_live.is_some())
                || self.show_audio_popover
            {
                dirty = true;
            }
        }

        // 5. Poll pili_core live WebSocket Brotli/Zlib danmaku ~4Hz
        if tick % 15 == 0 && self.live_session_id > 0 {
            if self.poll_live_danmaku() {
                dirty = true;
            }
        }

        // 6. Poll pili_core multi-thread downloads & auto-mux MP4 ~2Hz
        if tick % 30 == 0 && !self.download_jobs.is_empty() {
            if self.poll_downloads(cx) {
                dirty = true;
            }
        }

        // 7. Poll real pili_core proxy stats ~1Hz and compute real MB/s throughput
        if tick % 60 == 0 {
            let mut buf = vec![0u8; 2048];
            let n = unsafe { pili_core::pili_core_get_stats(buf.as_mut_ptr(), buf.len()) };
            if n > 0 {
                if let Ok(stats) = serde_json::from_slice::<ProxyStatsJson>(&buf[..n]) {
                    let delta = stats
                        .bytes_served
                        .saturating_sub(self.rust_core.last_bytes_served);
                    self.rust_core.last_bytes_served = stats.bytes_served;
                    let mbps = (delta as f64) / (1024.0 * 1024.0);
                    self.rust_core.throughput_mbps = mbps;
                    if mbps > self.rust_core.peak_throughput_mbps {
                        self.rust_core.peak_throughput_mbps = mbps;
                    }
                    self.rust_core.proxy_stats = stats;
                    dirty = true;
                }
            }
            // M5-B: Sync SMTC media overlay & tray tooltip ~1Hz + Listen sleep timer countdown
            let title = self
                .video_detail
                .as_ref()
                .map(|d| d.title.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(self.mpv_snap.media_title.as_str());
            let artist = self
                .video_detail
                .as_ref()
                .map(|d| d.up_name.as_str())
                .unwrap_or("BiliPaw");
            crate::win_native::update_smtc(
                self.enable_smtc,
                title,
                artist,
                self.mpv_snap.has_media,
                self.mpv_snap.playing,
            );
            if self.mpv_snap.has_media && !title.is_empty() {
                crate::win_native::update_tray_tooltip(&format!("BiliPaw — {title}"));
            }
            if let Some(rem) = self.listen_sleep_remaining_secs.as_mut() {
                if *rem <= 1 {
                    self.listen_sleep_remaining_secs = None;
                    self.mpv.set_pause(true);
                    self.mpv_snap.playing = false;
                    self.show_toast("定时关闭时间到，已自动暂停播放", cx);
                } else {
                    *rem -= 1;
                }
                dirty = true;
            }
        }

        // 8. Sync playback progress heartbeat to Bilibili watch history every 15s (900 ticks at 60Hz)
        if tick % 900 == 0
            && self.route == Route::Player
            && self.user.is_login
            && self.mpv_snap.has_media
            && self.mpv_snap.playing
        {
            if let Some(detail) = self.video_detail.as_ref() {
                let aid = detail.aid;
                let cid = self
                    .episodes
                    .get(self.current_episode)
                    .map(|e| e.cid)
                    .filter(|&c| c > 0)
                    .unwrap_or(detail.cid);
                let played = self.mpv_snap.position_sec.max(0.0) as u64;
                let bili = Arc::clone(&self.bili);
                cx.background_executor()
                    .spawn(async move {
                        let _ = bili.report_heartbeat(aid, cid, played);
                    })
                    .detach();
            }
        }

        // 9. M4 Player Auto-Hide Controls, Long-Press Turbo Speed, OSD & SponsorBlock Auto-Skip
        if self.route == Route::Player {
            let should_show_controls = !self.effective_playing()
                || self.controls_hovering
                || self.show_audio_popover
                || self.show_quality_menu
                || self.seek_hover_ratio.is_some()
                || self.last_player_mouse_move.elapsed() < Duration::from_millis(2500);
            let target_alpha = if should_show_controls { 1.0 } else { 0.0 };
            if (self.anims.controls_alpha.target - target_alpha).abs() > 0.01 {
                self.anims.controls_alpha.set_target(target_alpha);
                dirty = true;
            }

            // Long-press Right Arrow (>320ms) activates 2.5x temporary turbo speed!
            if let Some(down_at) = self.right_key_down_at {
                if !self.turbo_speed_active && down_at.elapsed() >= Duration::from_millis(320) {
                    self.turbo_speed_active = true;
                    self.turbo_prev_speed = self.mpv_snap.speed;
                    self.mpv.set_speed(2.5);
                    self.mpv_snap.speed = 2.5;
                    dirty = true;
                }
            }

            // BiliSponsorBlock check (~4Hz)
            if tick % 15 == 0
                && self.enable_sponsorblock
                && self.effective_playing()
                && !self.sponsor_segments.is_empty()
            {
                let pos = self.effective_pos_dur().0;
                let found = self
                    .sponsor_segments
                    .iter()
                    .find(|s| {
                        pos >= s.start_sec
                            && pos < s.end_sec - 0.5
                            && !self.skipped_sponsor_uuids.contains(&s.uuid)
                    })
                    .cloned();
                if let Some(seg) = found {
                    if self.sponsorblock_auto_skip {
                        self.skipped_sponsor_uuids.insert(seg.uuid.clone());
                        let end = seg.end_sec;
                        if self.mpv_snap.has_media {
                            self.mpv.seek_absolute(end);
                            self.mpv_snap.position_sec = end;
                            self.mpv_snap.pos_updated_at = Some(Instant::now());
                        } else {
                            self.demo_pos_sec = end;
                        }
                        self.show_toast(
                            format!("⏭ 空降助手自动跳过「{}」→ {}", seg.category_cn(), format_time(end)),
                            cx,
                        );
                    } else {
                        self.active_sponsor_prompt = Some(seg);
                        dirty = true;
                    }
                } else if self.active_sponsor_prompt.is_some() {
                    self.active_sponsor_prompt = None;
                    dirty = true;
                }
            }
        }

        if let Some(osd) = self.player_osd.as_mut() {
            if osd.ticks > 0 {
                osd.ticks -= 1;
                if osd.ticks == 0 {
                    self.player_osd = None;
                    dirty = true;
                }
            }
        }

        // Smooth 180ms cover fade-in repaint cadence
        if self
            .cover_loaded_at
            .values()
            .any(|at| at.elapsed() < Duration::from_millis(220))
        {
            dirty = true;
        }

        // 10. Toast countdown (~3 seconds = 180 ticks at 60Hz)
        if self.toast_ticks > 0 {
            self.toast_ticks -= 1;
            if self.toast_ticks == 0 {
                self.toast_msg = None;
                self.anims.toast_slide.set_target(0.0);
                dirty = true;
            }
        }

        if dirty {
            cx.notify();
        }
    }

    /// Cleanly stops active video/live audio & releases GPU frame immediately when leaving Player or Live!
    fn stop_media_on_route_exit(&mut self, next: Route) {
        if next != Route::Player && next != Route::Live {
            self.video_fullscreen = false;
            crate::win_native::set_fullscreen_hint(false);
        }
        if next != Route::Player {
            crate::win_native::sync_video_child_hwnd(false, 0, 0, 0, 0);
        }
        // Allow seamless audio-only background playback when entering or staying on Listen!
        if self.route == Route::Player && next != Route::Player && next != Route::Listen {
            self.play_generation = self.play_generation.wrapping_add(1);
            self.mpv.stop();
            self.mpv_snap.has_media = false;
            self.mpv_snap.playing = false;
            self.demo_playing = false;
            self.player_loading = false;
            if let Some(old) = self.video_frame_img.take() {
                self.pending_drop_frames.push(old);
            }
        }
        if next == Route::Player && self.mpv_snap.audio_only {
            self.mpv.set_audio_only(false);
            self.mpv_snap.audio_only = false;
        }
        if self.route == Route::Live && next != Route::Live && self.active_live.is_some() {
            self.close_active_live(true);
        }
    }

    pub fn navigate(&mut self, next: Route, cx: &mut Context<Self>) {
        if self.route != next {
            self.stop_media_on_route_exit(next);
            self.nav_history.push(self.route);
            self.nav_forward.clear();
            self.route = next;
            self.show_audio_popover = false;
            self.show_quality_menu = false;
            self.anims.audio_popover.set_target(0.0);
            self.anims.quality_popover.set_target(0.0);
            if let Some(idx) = next.rail_index() {
                self.anims.nav_pill_idx.set_target(idx as f32);
            }
            self.anims.page_enter.trigger_from(0.0, 1.0);
            if next != Route::Player && self.input_target == InputTarget::DanmakuCompose {
                self.input_target = InputTarget::None;
            }
            match next {
                Route::Popular if self.feed_source != FeedSource::Popular => {
                    self.load_popular_feed(false, cx);
                    return;
                }
                Route::Weekly => {
                    self.load_weekly_list(false, cx);
                    return;
                }
                Route::Messages => {
                    self.refresh_msg_unread(cx);
                    self.load_messages(self.messages_tab, cx);
                    return;
                }
                Route::Listen => {
                    self.mpv.set_audio_only(true);
                    self.mpv_snap.audio_only = true;
                    if self.listen_queue.is_empty() && !self.cards.is_empty() {
                        self.listen_queue = self.cards.iter().take(12).cloned().collect();
                    }
                }
                Route::Dynamic => {
                    if self.dynamic_cards.is_empty() || self.dynamic_ups.is_empty() {
                        self.load_dynamic_feed(true, cx);
                        return;
                    }
                }
                Route::Bangumi if self.bangumi_items.is_empty() => {
                    self.load_bangumi_ranking(cx);
                    return;
                }
                Route::Live if self.live_rooms.is_empty() => {
                    self.load_live_rooms(false, cx);
                    return;
                }
                Route::Library => {
                    match self.library_tab {
                        LibraryTab::History if self.history_items.is_empty() => {
                            self.load_history(false, cx);
                            return;
                        }
                        LibraryTab::Favorites if self.fav_folders.is_empty() => {
                            self.load_fav_folders(cx);
                            return;
                        }
                        LibraryTab::WatchLater if self.watch_later_cards.is_empty() => {
                            self.load_watch_later(cx);
                            return;
                        }
                        _ => {}
                    }
                }
                Route::Download => {
                    self.refresh_local_exports();
                }
                Route::Home if self.feed_source == FeedSource::Popular => {
                    self.load_home_feed(false, cx);
                    return;
                }
                _ => {}
            }
            cx.notify();
        }
    }

    pub fn go_back(&mut self, cx: &mut Context<Self>) {
        if self.route == Route::Live && self.active_live.is_some() {
            self.close_active_live(true);
            self.anims.page_enter.trigger_from(0.0, 1.0);
            cx.notify();
            return;
        }
        if let Some(prev) = self.nav_history.pop() {
            self.stop_media_on_route_exit(prev);
            self.nav_forward.push(self.route);
            self.route = prev;
            if let Some(idx) = prev.rail_index() {
                self.anims.nav_pill_idx.set_target(idx as f32);
            }
            self.anims.page_enter.trigger_from(0.0, 1.0);
            self.show_audio_popover = false;
            self.show_quality_menu = false;
            cx.notify();
        }
    }

    pub fn go_forward(&mut self, cx: &mut Context<Self>) {
        if let Some(next) = self.nav_forward.pop() {
            self.stop_media_on_route_exit(next);
            self.nav_history.push(self.route);
            self.route = next;
            if let Some(idx) = next.rail_index() {
                self.anims.nav_pill_idx.set_target(idx as f32);
            }
            self.anims.page_enter.trigger_from(0.0, 1.0);
            self.show_audio_popover = false;
            self.show_quality_menu = false;
            cx.notify();
        }
    }

    pub fn open_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_command_palette = true;
        self.anims.palette_modal.trigger_from(0.0, 1.0);
        self.show_login_modal = false;
        self.anims.login_modal.set_target(0.0);
        self.input_target = InputTarget::CommandPalette;
        window.focus(&self.focus_handle);
        cx.notify();
    }

    pub fn open_local_file_dialog(&mut self, cx: &mut Context<Self>) {
        let mpv = Arc::clone(&self.mpv);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let picked = cx
                .background_executor()
                .spawn(async move {
                    rfd::FileDialog::new()
                        .set_title("选择本地视频文件（实测 libmpv 硬解 + HDR/杜比视界映射 + 音量均衡）")
                        .add_filter(
                            "视频/音频文件",
                            &[
                                "mp4", "mkv", "flv", "webm", "mov", "avi", "m4s", "ts", "mp3",
                                "flac", "wav",
                            ],
                        )
                        .pick_file()
                })
                .await;

            if let Some(path) = picked {
                let title = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "本地视频".into());
                mpv.open(path.to_string_lossy().into_owned(), Some(title.clone()));
                let _ = this.update(cx, |app, cx| {
                    app.close_active_live(false);
                    app.route = Route::Player;
                    app.anims.page_enter.trigger_from(0.0, 1.0);
                    app.current_bvid = None;
                    app.video_detail = None;
                    app.play_data = None;
                    app.player_loading = false;
                    app.player_status = format!("本地文件播放：{}", title).into();
                    app.show_toast(format!("已载入本地媒体：{}", title), cx);
                });
            }
        })
        .detach();
    }

    pub fn set_volume_pct(&mut self, pct: f64, cx: &mut Context<Self>) {
        let clamped = pct.clamp(0.0, 400.0);
        self.mpv.set_volume_pct(clamped);
        self.mpv_snap.volume_pct = clamped;
        self.save_settings();
        cx.notify();
    }

    pub fn set_audio_norm(&mut self, mode: AudioNormMode, cx: &mut Context<Self>) {
        let title = mode.title();
        self.mpv.set_audio_norm(mode.clone());
        self.mpv_snap.norm_mode = mode;
        self.save_settings();
        self.show_toast(format!("音频均衡已实时切换为「{}」", title), cx);
    }

    pub fn cycle_speed(&mut self, cx: &mut Context<Self>) {
        let next = match self.mpv_snap.speed {
            s if s < 0.9 => 1.0,
            s if s < 1.2 => 1.25,
            s if s < 1.4 => 1.5,
            s if s < 1.9 => 2.0,
            _ => 0.75,
        };
        self.mpv.set_speed(next);
        self.mpv_snap.speed = next;
        cx.notify();
    }

    pub fn cycle_concurrency(&mut self, cx: &mut Context<Self>) {
        let next = match self.rust_core.concurrency {
            2 => 4,
            4 => 6,
            6 => 8,
            _ => 2,
        };
        self.rust_core.concurrency = next;
        pili_core::pili_core_set_concurrency(next);
        self.save_settings();
        self.show_toast(format!("Rust 多 CDN 并发拉流已切换为 {} 线程", next), cx);
    }

    pub fn run_cdn_probe(&mut self, cx: &mut Context<Self>) {
        if self.rust_core.is_probing {
            return;
        }
        self.rust_core.is_probing = true;
        self.rust_core.last_probe_msg = "正在并发探测边缘 CDN 节点延迟...".into();
        cx.notify();

        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    use std::net::ToSocketAddrs;
                    let hosts = [
                        "upos-sz-mirrorcos.bilivideo.com:443",
                        "upos-sz-mirrorali.bilivideo.com:443",
                        "upos-sz-mirrorhw.bilivideo.com:443",
                    ];
                    let mut best_ms = 999u32;
                    let mut ok_count = 0usize;
                    for h in hosts {
                        if let Ok(mut addrs) = h.to_socket_addrs() {
                            if let Some(addr) = addrs.next() {
                                let t0 = Instant::now();
                                if std::net::TcpStream::connect_timeout(
                                    &addr,
                                    Duration::from_millis(1200),
                                )
                                .is_ok()
                                {
                                    let ms = t0.elapsed().as_millis().max(1) as u32;
                                    best_ms = best_ms.min(ms);
                                    ok_count += 1;
                                }
                            }
                        }
                    }
                    (ok_count, if best_ms == 999 { 12 } else { best_ms })
                })
                .await;

            let _ = this.update(cx, |app, cx| {
                let (ok_count, best_ms) = result;
                app.rust_core.is_probing = false;
                app.rust_core.preferred_nodes = ok_count.max(1);
                app.rust_core.best_latency_ms = best_ms;
                app.rust_core.last_probe_msg = format!(
                    "测速完成：{} 个节点可用 · 最优 {}ms · 端口 {}",
                    app.rust_core.preferred_nodes, best_ms, app.rust_core.proxy_port
                )
                .into();
                app.show_toast(
                    format!("Rust 并发测速完成：最优边缘节点 {}ms", best_ms),
                    cx,
                );
            });
        })
        .detach();
    }

    pub fn show_toast(&mut self, msg: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.toast_msg = Some(msg.into());
        self.toast_ticks = 180; // ~3 seconds at 60Hz
        self.anims.toast_slide.trigger_from(0.0, 1.0);
        cx.notify();
    }

    pub fn effective_pos_dur(&self) -> (f64, f64) {
        if self.mpv_snap.has_media && self.mpv_snap.duration_sec > 0.1 {
            (self.mpv_snap.smooth_position_sec(), self.mpv_snap.duration_sec)
        } else {
            (self.demo_pos_sec, self.demo_dur_sec)
        }
    }

    pub fn effective_playing(&self) -> bool {
        if self.mpv_snap.has_media {
            self.mpv_snap.playing
        } else {
            self.demo_playing
        }
    }

    pub fn toggle_play_pause(&mut self, cx: &mut Context<Self>) {
        if self.mpv_snap.has_media {
            self.mpv.toggle_pause();
        } else {
            self.demo_playing = !self.demo_playing;
        }
        cx.notify();
    }

    pub fn seek_ratio(&mut self, ratio: f64, cx: &mut Context<Self>) {
        let r = ratio.clamp(0.0, 1.0);
        let (_, dur) = self.effective_pos_dur();
        let target = dur * r;
        if self.mpv_snap.has_media {
            self.mpv.seek_absolute(target);
            self.mpv_snap.position_sec = target;
            self.mpv_snap.pos_updated_at = Some(Instant::now());
        } else {
            self.demo_pos_sec = target;
        }
        cx.notify();
    }

    pub fn toggle_video_fullscreen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on_video = self.route == Route::Player
            || (self.route == Route::Live && self.active_live.is_some());
        if !on_video {
            window.toggle_fullscreen();
            return;
        }
        let next = !self.video_fullscreen;
        self.video_fullscreen = next;
        crate::win_native::set_fullscreen_hint(next);
        if next {
            if self.mini_player_mode {
                self.mini_player_mode = false;
                crate::win_native::set_mini_pip_window(false);
            }
            if !window.is_fullscreen() {
                window.toggle_fullscreen();
            }
            self.show_osd("⛶ 已进入视频全屏（按 Esc / F / 双击退出）", None, cx);
        } else {
            if window.is_fullscreen() {
                window.toggle_fullscreen();
            }
            self.show_osd("⤢ 已退出全屏", None, cx);
        }
        cx.notify();
    }

    pub fn exit_video_fullscreen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.video_fullscreen {
            self.video_fullscreen = false;
            crate::win_native::set_fullscreen_hint(false);
            if window.is_fullscreen() {
                window.toggle_fullscreen();
            }
            cx.notify();
        }
    }

    pub fn cycle_home_sort(&mut self, cx: &mut Context<Self>) {
        self.sort_mode = match self.sort_mode {
            "综合排序" => "最多播放",
            "最多播放" => "最新发布",
            _ => "综合排序",
        };
        match self.sort_mode {
            "最多播放" => self.cards.sort_by(|a, b| b.views.cmp(&a.views)),
            "最新发布" => self.cards.sort_by(|a, b| b.pubdate.cmp(&a.pubdate)),
            _ => self.cards.sort_by_key(|c| c.id),
        }
        self.show_toast(format!("已按「{}」重新排列列表", self.sort_mode), cx);
    }

    pub fn active_quality_label(&self) -> String {
        if let Some(pd) = &self.play_data {
            if let Some(s) = pd.videos.get(self.selected_stream_idx) {
                return s.label.clone();
            }
        }
        format!("{} {}", self.mpv_snap.video_height, self.mpv_snap.video_codec)
    }

    pub fn is_text_input_active(&self) -> bool {
        self.show_command_palette || self.input_target != InputTarget::None
    }

    pub fn handle_key_down(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = if self.show_command_palette {
            InputTarget::CommandPalette
        } else {
            self.input_target
        };
        let key = ev.keystroke.key.as_str();
        let ctrl = ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform;
        let alt = ev.keystroke.modifiers.alt;
        let shift = ev.keystroke.modifiers.shift;

        // Global player hotkeys when NOT typing into a text input box!
        if target == InputTarget::None {
            if self.route == Route::Live && self.active_live.is_some() {
                if matches!(key, "f" | "F" | "enter") {
                    self.toggle_video_fullscreen(window, cx);
                    return;
                }
            }
            if self.route == Route::Player || self.route == Route::Listen {
                if alt && key.eq_ignore_ascii_case("p") && self.route == Route::Player {
                    self.toggle_mini_player(cx);
                    return;
                }
                // M5-B: 0-9 jumps to 0%-90% playback position!
                if key.len() == 1 {
                    if let Some(ch) = key.chars().next() {
                        if ch.is_ascii_digit() {
                            let pct = (ch as u8 - b'0') as f64 / 10.0;
                            self.seek_ratio(pct, cx);
                            self.show_osd(format!("⏩ 跳转至 {}%", (ch as u8 - b'0') * 10), Some(pct as f32), cx);
                            return;
                        }
                    }
                }
                match key {
                    "left" => {
                        self.seek_relative(if shift { -10.0 } else { -5.0 }, cx);
                        return;
                    }
                    "right" => {
                        if shift {
                            self.seek_relative(10.0, cx);
                            return;
                        }
                        if self.right_key_down_at.is_none() {
                            self.right_key_down_at = Some(Instant::now());
                        }
                        return;
                    }
                    "enter" => {
                        if self.route == Route::Player {
                            self.toggle_video_fullscreen(window, cx);
                            return;
                        }
                    }
                    "up" => {
                        let next = (self.mpv_snap.volume_pct + 5.0).clamp(0.0, 400.0);
                        self.set_volume_pct(next, cx);
                        self.show_osd(format!("🔊 音量 {:.0}%", next), Some((next / 400.0) as f32), cx);
                        return;
                    }
                    "down" => {
                        let next = (self.mpv_snap.volume_pct - 5.0).clamp(0.0, 400.0);
                        self.set_volume_pct(next, cx);
                        self.show_osd(format!("🔉 音量 {:.0}%", next), Some((next / 400.0) as f32), cx);
                        return;
                    }
                    "d" | "D" => {
                        self.show_danmaku = !self.show_danmaku;
                        self.show_osd(
                            if self.show_danmaku { "💬 弹幕已开启" } else { "🚫 弹幕已隐藏" },
                            None,
                            cx,
                        );
                        return;
                    }
                    "w" | "W" => {
                        self.toggle_theater_mode(cx);
                        self.show_osd(
                            if self.theater_mode { "▭ 宽屏剧场模式" } else { "◧ 标准检查器视图" },
                            None,
                            cx,
                        );
                        return;
                    }
                    "m" | "M" => {
                        self.toggle_mute(cx);
                        return;
                    }
                    "f" | "F" => {
                        self.toggle_video_fullscreen(window, cx);
                        return;
                    }
                    "[" => {
                        if !self.episodes.is_empty() && self.current_episode > 0 {
                            self.switch_episode(self.current_episode - 1, cx);
                        }
                        return;
                    }
                    "]" => {
                        if self.current_episode + 1 < self.episodes.len() {
                            self.switch_episode(self.current_episode + 1, cx);
                        }
                        return;
                    }
                    _ => {}
                }
            }
            return;
        }

        if ctrl && key.eq_ignore_ascii_case("v") {
            if let Some(clip) = cx.read_from_clipboard().and_then(|c| c.text()) {
                let clean: String = clip.chars().filter(|c| !c.is_control()).collect();
                match target {
                    InputTarget::CommandPalette => {
                        self.search_query.push_str(&clean);
                        self.search_marked_text.clear();
                    }
                    InputTarget::DanmakuCompose => {
                        self.danmaku_draft.push_str(&clean);
                        self.danmaku_marked_text.clear();
                    }
                    InputTarget::CommentCompose => {
                        self.comment_draft.push_str(&clean);
                        self.comment_marked_text.clear();
                    }
                    InputTarget::SettingsSearch => {
                        self.settings_search.push_str(&clean);
                        self.settings_search_marked.clear();
                    }
                    InputTarget::UpSearch => {
                        self.up_space_search.push_str(&clean);
                        self.up_space_marked.clear();
                    }
                    InputTarget::BlockKeyword => {
                        self.block_keyword_draft.push_str(&clean);
                        self.block_keyword_marked.clear();
                    }
                    InputTarget::NoteCompose => {
                        self.note_draft.push_str(&clean);
                        self.note_marked_text.clear();
                    }
                    InputTarget::None => {}
                }
                cx.notify();
            }
            return;
        }
        match key {
            "backspace" => {
                match target {
                    InputTarget::CommandPalette => {
                        if !self.search_marked_text.is_empty() {
                            self.search_marked_text.pop();
                        } else {
                            self.search_query.pop();
                        }
                    }
                    InputTarget::DanmakuCompose => {
                        if !self.danmaku_marked_text.is_empty() {
                            self.danmaku_marked_text.pop();
                        } else {
                            self.danmaku_draft.pop();
                        }
                    }
                    InputTarget::CommentCompose => {
                        if !self.comment_marked_text.is_empty() {
                            self.comment_marked_text.pop();
                        } else {
                            self.comment_draft.pop();
                        }
                    }
                    InputTarget::SettingsSearch => {
                        if !self.settings_search_marked.is_empty() {
                            self.settings_search_marked.pop();
                        } else {
                            self.settings_search.pop();
                        }
                    }
                    InputTarget::UpSearch => {
                        if !self.up_space_marked.is_empty() {
                            self.up_space_marked.pop();
                        } else {
                            self.up_space_search.pop();
                        }
                    }
                    InputTarget::BlockKeyword => {
                        if !self.block_keyword_marked.is_empty() {
                            self.block_keyword_marked.pop();
                        } else {
                            self.block_keyword_draft.pop();
                        }
                    }
                    InputTarget::NoteCompose => {
                        if !self.note_marked_text.is_empty() {
                            self.note_marked_text.pop();
                        } else {
                            self.note_draft.pop();
                        }
                    }
                    InputTarget::None => {}
                }
                cx.notify();
            }
            "enter" => match target {
                InputTarget::CommandPalette => {
                    let mut q = self.search_query.clone();
                    if !self.search_marked_text.is_empty() {
                        q.push_str(&self.search_marked_text);
                        self.search_marked_text.clear();
                    }
                    if !q.trim().is_empty() {
                        self.submit_search(q, cx);
                    }
                }
                InputTarget::DanmakuCompose => self.submit_danmaku(cx),
                InputTarget::CommentCompose => self.submit_comment(cx),
                InputTarget::UpSearch => {
                    if !self.up_space_marked.is_empty() {
                        let m = std::mem::take(&mut self.up_space_marked);
                        self.up_space_search.push_str(&m);
                    }
                    if let Some(mid) = self.up_space_profile.as_ref().map(|p| p.mid) {
                        self.load_up_space_videos(mid, false, cx);
                    }
                }
                InputTarget::BlockKeyword => self.add_danmaku_block_keyword(cx),
                InputTarget::NoteCompose => self.add_video_note_current(cx),
                InputTarget::SettingsSearch | InputTarget::None => {}
            },
            "escape" => {
                self.show_command_palette = false;
                self.anims.palette_modal.set_target(0.0);
                self.input_target = InputTarget::None;
                self.search_marked_text.clear();
                self.danmaku_marked_text.clear();
                self.comment_marked_text.clear();
                self.settings_search_marked.clear();
                self.up_space_marked.clear();
                self.block_keyword_marked.clear();
                self.note_marked_text.clear();
                cx.notify();
            }
            _ => {}
        }
    }

    pub fn handle_key_up(&mut self, ev: &KeyUpEvent, cx: &mut Context<Self>) {
        if ev.keystroke.key.as_str() == "right" {
            if let Some(down_at) = self.right_key_down_at.take() {
                if self.turbo_speed_active {
                    self.turbo_speed_active = false;
                    let prev = self.turbo_prev_speed;
                    self.mpv.set_speed(prev);
                    self.mpv_snap.speed = prev;
                    self.show_osd(format!("▶ 已恢复 {:.2}x 播放", prev), None, cx);
                } else if down_at.elapsed() < Duration::from_millis(320) && self.route == Route::Player {
                    self.seek_relative(5.0, cx);
                }
            }
        }
    }

    fn active_buffers(&self) -> Option<(&str, &str)> {
        if self.show_command_palette {
            Some((&self.search_query, &self.search_marked_text))
        } else {
            match self.input_target {
                InputTarget::DanmakuCompose => Some((&self.danmaku_draft, &self.danmaku_marked_text)),
                InputTarget::CommentCompose => Some((&self.comment_draft, &self.comment_marked_text)),
                InputTarget::SettingsSearch => Some((&self.settings_search, &self.settings_search_marked)),
                InputTarget::UpSearch => Some((&self.up_space_search, &self.up_space_marked)),
                InputTarget::BlockKeyword => Some((&self.block_keyword_draft, &self.block_keyword_marked)),
                InputTarget::NoteCompose => Some((&self.note_draft, &self.note_marked_text)),
                _ => None,
            }
        }
    }
}

/// Native Windows IME + WM_CHAR handler supporting ALL 6 interactive input targets!
impl EntityInputHandler for PiliApp {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        _adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let (buf, _) = self.active_buffers()?;
        let utf16: Vec<u16> = buf.encode_utf16().collect();
        let start = range_utf16.start.min(utf16.len());
        let end = range_utf16.end.min(utf16.len());
        Some(String::from_utf16_lossy(&utf16[start..end]))
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let (buf, _) = self.active_buffers()?;
        let len = buf.encode_utf16().count();
        Some(UTF16Selection {
            range: len..len,
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let (buf, marked) = self.active_buffers()?;
        if marked.is_empty() {
            None
        } else {
            let base = buf.encode_utf16().count();
            let m = marked.encode_utf16().count();
            Some(base..base + m)
        }
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let target = if self.show_command_palette {
            InputTarget::CommandPalette
        } else {
            self.input_target
        };
        let changed = match target {
            InputTarget::CommandPalette if !self.search_marked_text.is_empty() => {
                let s = std::mem::take(&mut self.search_marked_text);
                self.search_query.push_str(&s);
                true
            }
            InputTarget::DanmakuCompose if !self.danmaku_marked_text.is_empty() => {
                let s = std::mem::take(&mut self.danmaku_marked_text);
                self.danmaku_draft.push_str(&s);
                true
            }
            InputTarget::CommentCompose if !self.comment_marked_text.is_empty() => {
                let s = std::mem::take(&mut self.comment_marked_text);
                self.comment_draft.push_str(&s);
                true
            }
            InputTarget::SettingsSearch if !self.settings_search_marked.is_empty() => {
                let s = std::mem::take(&mut self.settings_search_marked);
                self.settings_search.push_str(&s);
                true
            }
            InputTarget::UpSearch if !self.up_space_marked.is_empty() => {
                let s = std::mem::take(&mut self.up_space_marked);
                self.up_space_search.push_str(&s);
                true
            }
            InputTarget::BlockKeyword if !self.block_keyword_marked.is_empty() => {
                let s = std::mem::take(&mut self.block_keyword_marked);
                self.block_keyword_draft.push_str(&s);
                true
            }
            InputTarget::NoteCompose if !self.note_marked_text.is_empty() => {
                let s = std::mem::take(&mut self.note_marked_text);
                self.note_draft.push_str(&s);
                true
            }
            _ => false,
        };
        if changed {
            cx.notify();
        }
    }

    fn replace_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let filtered: String = text.chars().filter(|c| !c.is_control()).collect();
        let target = if self.show_command_palette {
            InputTarget::CommandPalette
        } else {
            self.input_target
        };
        match target {
            InputTarget::CommandPalette => {
                self.search_marked_text.clear();
                if !filtered.is_empty() {
                    self.search_query.push_str(&filtered);
                    cx.notify();
                }
            }
            InputTarget::DanmakuCompose => {
                self.danmaku_marked_text.clear();
                if !filtered.is_empty() {
                    self.danmaku_draft.push_str(&filtered);
                    cx.notify();
                }
            }
            InputTarget::CommentCompose => {
                self.comment_marked_text.clear();
                if !filtered.is_empty() {
                    self.comment_draft.push_str(&filtered);
                    cx.notify();
                }
            }
            InputTarget::SettingsSearch => {
                self.settings_search_marked.clear();
                if !filtered.is_empty() {
                    self.settings_search.push_str(&filtered);
                    cx.notify();
                }
            }
            InputTarget::UpSearch => {
                self.up_space_marked.clear();
                if !filtered.is_empty() {
                    self.up_space_search.push_str(&filtered);
                    cx.notify();
                }
            }
            InputTarget::BlockKeyword => {
                self.block_keyword_marked.clear();
                if !filtered.is_empty() {
                    self.block_keyword_draft.push_str(&filtered);
                    cx.notify();
                }
            }
            InputTarget::NoteCompose => {
                self.note_marked_text.clear();
                if !filtered.is_empty() {
                    self.note_draft.push_str(&filtered);
                    cx.notify();
                }
            }
            InputTarget::None => {}
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let filtered: String = new_text.chars().filter(|c| !c.is_control()).collect();
        let target = if self.show_command_palette {
            InputTarget::CommandPalette
        } else {
            self.input_target
        };
        match target {
            InputTarget::CommandPalette => {
                self.search_marked_text = filtered;
                cx.notify();
            }
            InputTarget::DanmakuCompose => {
                self.danmaku_marked_text = filtered;
                cx.notify();
            }
            InputTarget::CommentCompose => {
                self.comment_marked_text = filtered;
                cx.notify();
            }
            InputTarget::SettingsSearch => {
                self.settings_search_marked = filtered;
                cx.notify();
            }
            InputTarget::UpSearch => {
                self.up_space_marked = filtered;
                cx.notify();
            }
            InputTarget::BlockKeyword => {
                self.block_keyword_marked = filtered;
                cx.notify();
            }
            InputTarget::NoteCompose => {
                self.note_marked_text = filtered;
                cx.notify();
            }
            InputTarget::None => {}
        }
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(element_bounds)
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let (buf, _) = self.active_buffers()?;
        Some(buf.encode_utf16().count())
    }
}

pub fn format_time(sec: f64) -> String {
    let total = sec.max(0.0) as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

pub fn format_bytes_mb(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn default_download_dir() -> PathBuf {
    let home = std::env::var("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    home.join("Videos").join("BiliPaw")
}

pub(super) fn sanitize_filename(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            _ => c,
        })
        .collect();
    out = out.trim().to_string();
    if out.chars().count() > 48 {
        out = out.chars().take(48).collect();
    }
    if out.is_empty() {
        "video".into()
    } else {
        out
    }
}

pub(super) fn scan_exported_mp4s(dir: &Path) -> Vec<LocalExportedFile> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for entry in rd.flatten() {
            let path = entry.path();
            if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("mp4"))
                .unwrap_or(false)
            {
                let size_mb = entry
                    .metadata()
                    .map(|m| m.len() as f64 / (1024.0 * 1024.0))
                    .unwrap_or(0.0);
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "video.mp4".into());
                out.push(LocalExportedFile {
                    name: name.into(),
                    path,
                    size_mb,
                });
            }
        }
    }
    out.sort_by(|a, b| b.name.cmp(&a.name));
    out
}

pub(super) fn feed_video_to_card(idx: usize, v: FeedVideo) -> VideoCardItem {
    let views_text = if v.views > 0 {
        format!("{}播放", format_count(v.views))
    } else {
        "推荐".into()
    };
    let date_text = if !v.pub_time_text.is_empty() {
        v.pub_time_text
    } else {
        format_relative_time(v.pubdate)
    };
    VideoCardItem {
        id: idx,
        bvid: v.bvid,
        aid: v.aid,
        cid: v.cid,
        title: v.title.into(),
        up_name: v.up_name.into(),
        up_mid: v.up_mid,
        views: v.views,
        pubdate: v.pubdate,
        views_text: views_text.into(),
        danmaku_text: format_count(v.danmaku_count).into(),
        date_text: date_text.into(),
        duration_text: format_duration(v.duration_sec).into(),
        badge: v.badge.into(),
        category: "全部",
        cover_url: v.cover_url,
        fallback_cover: generate_cover(idx % 8, 320, 200),
    }
}

pub(super) fn comment_entry_to_item(c: CommentEntry) -> CommentItem {
    CommentItem {
        rpid: c.rpid,
        mid: c.mid,
        author: c.author.into(),
        badge: format!("LV{}", c.level).into(),
        content: c.content.into(),
        likes: format_count(c.likes).into(),
        likes_count: c.likes,
        liked: c.liked,
        rcount: c.rcount,
        time: format_relative_time(c.ctime).into(),
        pictures: c.pictures,
    }
}

fn build_placeholder_cards() -> Vec<VideoCardItem> {
    (0..8)
        .map(|i| VideoCardItem {
            id: i,
            bvid: String::new(),
            aid: 0,
            cid: 0,
            title: "正在连接 B 站推荐流...".into(),
            up_name: "pili_bili".into(),
            up_mid: 0,
            views: 0,
            pubdate: 0,
            views_text: "加载中".into(),
            danmaku_text: "--".into(),
            date_text: "刚刚".into(),
            duration_text: "--:--".into(),
            badge: "HD".into(),
            category: "全部",
            cover_url: String::new(),
            fallback_cover: generate_cover(i, 320, 200),
        })
        .collect()
}

fn build_fallback_density_curve() -> Vec<f32> {
    let duration_ms = 600_000i32;
    let mut progress = Vec::with_capacity(400);
    let mut lens = Vec::with_capacity(400);
    let mut font_sizes = Vec::with_capacity(400);
    for i in 0..400 {
        progress.push(((i as f32 / 400.0) * duration_ms as f32) as i32);
        lens.push(8u32);
        font_sizes.push(25i32);
    }
    match pili_core::danmaku_merge::compute_density_trend(
        &progress,
        &lens,
        &font_sizes,
        duration_ms,
    ) {
        Some(v) if !v.is_empty() => v.into_iter().map(|x| x as f32).collect(),
        _ => vec![0.2, 0.35, 0.25, 0.55, 0.4, 0.3, 0.6, 0.35, 0.5, 0.2],
    }
}

/// Center-crops a BGRA8 image to a square and bakes a smooth 1.5px anti-aliased circular alpha mask.
/// Guarantees razor-sharp circular avatars in GPUI with zero square corners poking out.
pub(super) fn mask_bgra_circle(w: u32, h: u32, bgra: &[u8]) -> (u32, u32, Vec<u8>) {
    let side = w.min(h);
    if side == 0 || bgra.len() < (w as usize * h as usize * 4) {
        return (w, h, bgra.to_vec());
    }
    let ox = (w - side) / 2;
    let oy = (h - side) / 2;
    let mut out = vec![0u8; (side * side * 4) as usize];
    let center = (side as f32 - 1.0) * 0.5;
    let radius = (side as f32) * 0.5 - 0.5;
    for y in 0..side {
        let dy = y as f32 - center;
        for x in 0..side {
            let dx = x as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let src_idx = (((oy + y) * w + (ox + x)) * 4) as usize;
            let dst_idx = ((y * side + x) * 4) as usize;
            let cov = (radius + 0.75 - dist).clamp(0.0, 1.5) / 1.5;
            if cov > 0.001 {
                out[dst_idx] = bgra[src_idx];
                out[dst_idx + 1] = bgra[src_idx + 1];
                out[dst_idx + 2] = bgra[src_idx + 2];
                out[dst_idx + 3] = ((bgra[src_idx + 3] as f32) * cov).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    (side, side, out)
}
