pub mod audio;
pub mod ffi;

use std::ffi::{c_int, c_void, CString};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

pub use audio::AudioNormMode;
use audio::AudioChainState;
use ffi::*;

#[derive(Debug, Clone)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    /// BGRA8 pixel data matching GPUI's native Windows RenderImage buffer format
    pub bgra: Vec<u8>,
    pub seq: u64,
}

#[derive(Debug, Clone)]
pub struct MpvSnapshot {
    pub available: bool,
    pub dll_path: Option<String>,
    pub error: Option<String>,
    pub has_media: bool,
    pub playing: bool,
    pub audio_only: bool,
    pub gpu_hwnd_active: bool,
    pub sub_delay_sec: f64,
    pub active_shaders: String,
    pub position_sec: f64,
    pub pos_updated_at: Option<Instant>,
    pub duration_sec: f64,
    pub volume_pct: f64,
    pub muted: bool,
    pub speed: f64,
    pub norm_mode: AudioNormMode,
    pub video_codec: String,
    pub audio_codec: String,
    pub hwdec_pref: String,
    pub hwdec_current: String,
    pub hdr_tonemap_curve: String,
    pub hdr_mode: String,
    pub video_width: i64,
    pub video_height: i64,
    pub fps: f64,
    pub bitrate_kbps: f64,
    pub media_title: String,
    pub media_uri: String,
    /// 24-band smoothed visual level bars (0.0..=1.0)
    pub level_bars: [f32; 24],
}

impl Default for MpvSnapshot {
    fn default() -> Self {
        Self {
            available: false,
            dll_path: None,
            error: None,
            has_media: false,
            playing: false,
            audio_only: false,
            gpu_hwnd_active: false,
            sub_delay_sec: 0.0,
            active_shaders: String::new(),
            position_sec: 0.0,
            pos_updated_at: None,
            duration_sec: 0.0,
            volume_pct: 100.0,
            muted: false,
            speed: 1.0,
            norm_mode: AudioNormMode::DynaudnormBoost,
            video_codec: "HEVC".into(),
            audio_codec: "AAC".into(),
            hwdec_pref: "auto-copy".into(),
            hwdec_current: "D3D11VA".into(),
            hdr_tonemap_curve: "bt.2390".into(),
            hdr_mode: "SDR".into(),
            video_width: 1920,
            video_height: 1080,
            fps: 60.0,
            bitrate_kbps: 0.0,
            media_title: String::new(),
            media_uri: String::new(),
            level_bars: [0.15; 24],
        }
    }
}

impl MpvSnapshot {
    /// Returns smooth 60fps+ interpolated playback timestamp without 10Hz polling stair-stepping.
    pub fn smooth_position_sec(&self) -> f64 {
        if !self.playing {
            return self.position_sec;
        }
        let Some(at) = self.pos_updated_at else {
            return self.position_sec;
        };
        let dt = at.elapsed().as_secs_f64().min(0.25) * self.speed;
        let est = self.position_sec + dt;
        if self.duration_sec > 0.1 {
            est.min(self.duration_sec)
        } else {
            est
        }
    }
}

/// Builds an mpv EDL URI combining separate DASH video and audio streams into one synchronized playback source.
pub fn build_edl_uri(video_url: &str, audio_url: Option<&str>) -> String {
    match audio_url.filter(|a| !a.is_empty()) {
        Some(a) => format!(
            "edl://!no_chapters;%{}%{};!new_stream;!no_chapters;%{}%{}",
            video_url.len(),
            video_url,
            a.len(),
            a
        ),
        None => video_url.to_string(),
    }
}

enum Cmd {
    Open {
        uri: String,
        title: Option<String>,
        start_sec: f64,
        loudnorm_override: Option<String>,
        hint_hdr_dovi: bool,
    },
    SetLoudnormOverride(Option<String>),
    SetPause(bool),
    TogglePause,
    SeekAbs(f64),
    SetVolume(f64),
    SetMute(bool),
    SetNorm(AudioNormMode),
    SetSpeed(f64),
    SetHwdec(String),
    SetHdrTonemap(String),
    SetAudioOnly(bool),
    AddSubtitle(String),
    SetSubDelay(f64),
    ClearSubtitles,
    SetGlslShaders(String),
    ScreenshotToFile(String),
    SetRenderSize(u32, u32),
    Stop,
    Shutdown,
}

#[derive(Default)]
struct WorkerSlot {
    tx: Option<Sender<Cmd>>,
    thread: Option<JoinHandle<()>>,
    gpu_hwnd: Option<isize>,
}

pub struct MpvEngine {
    worker: Mutex<WorkerSlot>,
    snapshot: Arc<Mutex<MpvSnapshot>>,
    latest_frame: Arc<Mutex<Option<VideoFrame>>>,
    frame_seq: Arc<AtomicU64>,
    cached_shaders: Mutex<String>,
}

struct RenderWakeFlag(AtomicBool);

unsafe extern "C" fn on_render_update(ctx: *mut c_void) {
    if !ctx.is_null() {
        let flag = &*(ctx as *const RenderWakeFlag);
        flag.0.store(true, Ordering::Release);
    }
}

impl MpvEngine {
    pub fn start() -> Self {
        let engine = Self {
            worker: Mutex::new(WorkerSlot::default()),
            snapshot: Arc::new(Mutex::new(MpvSnapshot::default())),
            latest_frame: Arc::new(Mutex::new(None)),
            frame_seq: Arc::new(AtomicU64::new(0)),
            cached_shaders: Mutex::new(String::new()),
        };
        engine.restart_backend(None);
        engine
    }

    /// Switches seamlessly between GPUI SW `RenderImage` mode (`None`) and zero-copy Win32 child `HWND`
    /// `vo=gpu` + `gpu-api=d3d11` mode (`Some(hwnd_raw)`), preserving audio, hwdec, HDR curve & shaders.
    pub fn restart_backend(&self, gpu_child_hwnd: Option<isize>) {
        let (prev_tx, prev_thread, prev_hwnd) = {
            let mut w = self.worker.lock();
            if w.gpu_hwnd == gpu_child_hwnd && w.tx.is_some() {
                return;
            }
            (w.tx.take(), w.thread.take(), w.gpu_hwnd)
        };
        if let Some(tx) = prev_tx {
            let _ = tx.send(Cmd::Shutdown);
        }
        if let Some(jh) = prev_thread {
            let _ = jh.join();
        }
        let _ = prev_hwnd;

        let (lib, dll_path) = match MpvLib::load() {
            Ok(v) => v,
            Err(err) => {
                self.snapshot.lock().error = Some(err);
                return;
            }
        };

        let (saved_norm, saved_vol, saved_hwdec, saved_curve, saved_audio_only) = {
            let mut s = self.snapshot.lock();
            s.available = true;
            s.dll_path = Some(dll_path.display().to_string());
            s.gpu_hwnd_active = gpu_child_hwnd.is_some();
            s.has_media = false;
            s.playing = false;
            (
                s.norm_mode.clone(),
                s.volume_pct,
                s.hwdec_pref.clone(),
                s.hdr_tonemap_curve.clone(),
                s.audio_only,
            )
        };
        *self.latest_frame.lock() = None;

        let (tx, rx) = mpsc::channel::<Cmd>();
        let snap_bg = Arc::clone(&self.snapshot);
        let frame_bg = Arc::clone(&self.latest_frame);
        let seq_bg = Arc::clone(&self.frame_seq);
        let initial_shaders = self.cached_shaders.lock().clone();

        let _ = tx.send(Cmd::SetNorm(saved_norm));
        let _ = tx.send(Cmd::SetVolume(saved_vol));
        let _ = tx.send(Cmd::SetHwdec(saved_hwdec));
        let _ = tx.send(Cmd::SetHdrTonemap(saved_curve));
        if saved_audio_only {
            let _ = tx.send(Cmd::SetAudioOnly(true));
        }
        if gpu_child_hwnd.is_some() && !initial_shaders.is_empty() {
            let _ = tx.send(Cmd::SetGlslShaders(initial_shaders));
        }

        let handle = thread::Builder::new()
            .name("pili-mpv-worker".into())
            .spawn(move || {
                run_mpv_loop(lib, rx, snap_bg, frame_bg, seq_bg, gpu_child_hwnd);
            })
            .ok();

        let mut w = self.worker.lock();
        w.tx = Some(tx);
        w.thread = handle;
        w.gpu_hwnd = gpu_child_hwnd;
    }

    fn send(&self, cmd: Cmd) {
        if let Some(tx) = self.worker.lock().tx.as_ref() {
            let _ = tx.send(cmd);
        }
    }

    pub fn open(&self, uri: impl Into<String>, title: Option<String>) {
        self.open_stream(uri, title, 0.0, None);
    }

    pub fn open_stream(
        &self,
        uri: impl Into<String>,
        title: Option<String>,
        start_sec: f64,
        loudnorm_override: Option<String>,
    ) {
        self.open_stream_ext(uri, title, start_sec, loudnorm_override, false);
    }

    pub fn open_stream_ext(
        &self,
        uri: impl Into<String>,
        title: Option<String>,
        start_sec: f64,
        loudnorm_override: Option<String>,
        hint_hdr_dovi: bool,
    ) {
        self.send(Cmd::Open {
            uri: uri.into(),
            title,
            start_sec: start_sec.max(0.0),
            loudnorm_override,
            hint_hdr_dovi,
        });
    }

    pub fn set_loudnorm_override(&self, graph: Option<String>) {
        self.send(Cmd::SetLoudnormOverride(graph));
    }

    pub fn set_pause(&self, paused: bool) {
        self.send(Cmd::SetPause(paused));
    }

    pub fn toggle_pause(&self) {
        self.send(Cmd::TogglePause);
    }

    pub fn seek_absolute(&self, sec: f64) {
        self.send(Cmd::SeekAbs(sec.max(0.0)));
    }

    pub fn set_volume_pct(&self, pct: f64) {
        let clamped = pct.clamp(0.0, 400.0);
        self.snapshot.lock().volume_pct = clamped;
        self.send(Cmd::SetVolume(clamped));
    }

    pub fn set_mute(&self, muted: bool) {
        self.snapshot.lock().muted = muted;
        self.send(Cmd::SetMute(muted));
    }

    pub fn toggle_mute(&self) -> bool {
        let next = {
            let mut s = self.snapshot.lock();
            s.muted = !s.muted;
            s.muted
        };
        self.send(Cmd::SetMute(next));
        next
    }

    pub fn set_hwdec(&self, mode: impl Into<String>) {
        let m = mode.into();
        self.snapshot.lock().hwdec_pref = m.clone();
        self.send(Cmd::SetHwdec(m));
    }

    pub fn set_hdr_tonemap(&self, curve: impl Into<String>) {
        let c = curve.into();
        self.snapshot.lock().hdr_tonemap_curve = c.clone();
        self.send(Cmd::SetHdrTonemap(c));
    }

    /// M5-B: Enables or disables audio-only podcast mode (`vid=no` to free video decode/VRAM).
    pub fn set_audio_only(&self, enabled: bool) {
        self.snapshot.lock().audio_only = enabled;
        if enabled {
            *self.latest_frame.lock() = None;
        }
        self.send(Cmd::SetAudioOnly(enabled));
    }

    /// M5-C: Adds an external subtitle file (SRT / VTT / ASS) and selects it immediately.
    pub fn add_subtitle(&self, path: impl Into<String>) {
        self.send(Cmd::AddSubtitle(path.into()));
    }

    /// M5-C: Sets subtitle sync offset in seconds (e.g. ±0.5s).
    pub fn set_sub_delay(&self, sec: f64) {
        self.snapshot.lock().sub_delay_sec = sec;
        self.send(Cmd::SetSubDelay(sec));
    }

    pub fn clear_subtitles(&self) {
        self.snapshot.lock().sub_delay_sec = 0.0;
        self.send(Cmd::ClearSubtitles);
    }

    /// M5-D: Applies Anime4K / custom GLSL shader chain (semicolon-separated paths on Windows).
    /// Only takes visible GPU effect when running in `vo=gpu` + `gpu-api=d3d11` child `HWND` mode.
    pub fn set_glsl_shaders(&self, shaders_list: impl Into<String>) {
        let s = shaders_list.into();
        *self.cached_shaders.lock() = s.clone();
        self.snapshot.lock().active_shaders = s.clone();
        self.send(Cmd::SetGlslShaders(s));
    }

    /// M5-D: Saves current decoded video frame to a file path (used for OCR fallback in GPU `HWND` mode).
    pub fn screenshot_to_file(&self, path: impl Into<String>) {
        self.send(Cmd::ScreenshotToFile(path.into()));
    }

    pub fn set_audio_norm(&self, mode: AudioNormMode) {
        self.snapshot.lock().norm_mode = mode.clone();
        self.send(Cmd::SetNorm(mode));
    }

    pub fn set_speed(&self, speed: f64) {
        let clamped = speed.clamp(0.25, 4.0);
        self.snapshot.lock().speed = clamped;
        self.send(Cmd::SetSpeed(clamped));
    }

    pub fn set_render_size(&self, w: u32, h: u32) {
        self.send(Cmd::SetRenderSize(w.clamp(320, 1920), h.clamp(180, 1080)));
    }

    pub fn stop(&self) {
        self.send(Cmd::Stop);
    }

    pub fn is_gpu_hwnd_mode(&self) -> bool {
        self.worker.lock().gpu_hwnd.is_some()
    }

    pub fn snapshot(&self) -> MpvSnapshot {
        self.snapshot.lock().clone()
    }

    pub fn current_frame_seq(&self) -> u64 {
        self.frame_seq.load(Ordering::Acquire)
    }

    /// Zero-copy ownership transfer of the latest decoded BGRA frame to the GPUI thread.
    pub fn take_latest_frame(&self) -> Option<VideoFrame> {
        self.latest_frame.lock().take()
    }
}

impl Drop for MpvEngine {
    fn drop(&mut self) {
        let (tx, jh) = {
            let mut w = self.worker.lock();
            (w.tx.take(), w.thread.take())
        };
        if let Some(tx) = tx {
            let _ = tx.send(Cmd::Shutdown);
        }
        if let Some(jh) = jh {
            let _ = jh.join();
        }
    }
}

fn run_mpv_loop(
    lib: MpvLib,
    rx: Receiver<Cmd>,
    snapshot: Arc<Mutex<MpvSnapshot>>,
    latest_frame: Arc<Mutex<Option<VideoFrame>>>,
    frame_seq: Arc<AtomicU64>,
    gpu_child_hwnd: Option<isize>,
) {
    unsafe {
        let ctx = (lib.mpv_create)();
        if ctx.is_null() {
            snapshot.lock().error = Some("mpv_create failed".into());
            return;
        }

        let is_gpu_hwnd = gpu_child_hwnd.is_some();
        if let Some(hwnd) = gpu_child_hwnd {
            // Zero-copy native Win32 child HWND mode: enables 4K D3D11VA + Anime4K GLSL + libass GPU danmaku!
            let _ = lib.set_option(ctx, "wid", &hwnd.to_string());
            let _ = lib.set_option(ctx, "vo", "gpu");
            let _ = lib.set_option(ctx, "gpu-api", "d3d11");
            let _ = lib.set_option(ctx, "gpu-context", "d3d11");
            let _ = lib.set_option(ctx, "hwdec", "d3d11va");
            let _ = lib.set_option(ctx, "sub-ass", "yes");
            let _ = lib.set_option(ctx, "target-colorspace-hint", "yes");
        } else {
            // Software render context (100% compatible with GPUI RenderImage zero-Z-order composition)
            let _ = lib.set_option(ctx, "vo", "libmpv");
            let _ = lib.set_option(ctx, "hwdec", "auto-copy");
        }

        let _ = lib.set_option(ctx, "idle", "yes");
        let _ = lib.set_option(ctx, "keep-open", "yes");
        let _ = lib.set_option(ctx, "volume-max", "400");
        let _ = lib.set_option(ctx, "video-sync", "audio");
        let _ = lib.set_option(ctx, "sw-fast", "yes");
        let _ = lib.set_option(ctx, "osd-level", "0");
        let _ = lib.set_option(ctx, "cache", "yes");
        let _ = lib.set_option(ctx, "cache-pause-initial", "no");
        let _ = lib.set_option(ctx, "cache-secs", "12");
        let _ = lib.set_option(ctx, "demuxer-max-bytes", "64MiB");
        let _ = lib.set_option(ctx, "demuxer-max-back-bytes", "16MiB");
        let _ = lib.set_option(ctx, "network-timeout", "8");
        let _ = lib.set_option(
            ctx,
            "demuxer-lavf-o",
            "reconnect=1,reconnect_streamed=1,reconnect_delay_max=2",
        );
        let _ = lib.set_option(
            ctx,
            "user-agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        );
        let _ = lib.set_option(ctx, "referrer", "https://www.bilibili.com/");

        if (lib.mpv_initialize)(ctx) < 0 {
            snapshot.lock().error = Some("mpv_initialize failed".into());
            (lib.mpv_terminate_destroy)(ctx);
            return;
        }

        // Only create SW render context when NOT using native GPU HWND output
        let mut render_ctx: *mut mpv_render_context = std::ptr::null_mut();
        let wake_flag = Box::new(RenderWakeFlag(AtomicBool::new(false)));
        let wake_ptr = (&*wake_flag as *const RenderWakeFlag) as *mut c_void;
        if !is_gpu_hwnd {
            let api_type = CString::new("sw").unwrap();
            let mut init_params = [
                mpv_render_param {
                    type_: MPV_RENDER_PARAM_API_TYPE,
                    data: api_type.as_ptr() as *mut c_void,
                },
                mpv_render_param {
                    type_: MPV_RENDER_PARAM_INVALID,
                    data: std::ptr::null_mut(),
                },
            ];
            let rc_render =
                (lib.mpv_render_context_create)(&mut render_ctx, ctx, init_params.as_mut_ptr());
            if rc_render >= 0 && !render_ctx.is_null() {
                (lib.mpv_render_context_set_update_callback)(
                    render_ctx,
                    on_render_update,
                    wake_ptr,
                );
            }
        }

        let mut audio_chain = AudioChainState::default();
        audio_chain.apply_norm(&lib, ctx, AudioNormMode::DynaudnormBoost);
        audio_chain.apply_volume(&lib, ctx, 100.0);

        let sw_format = CString::new("bgr0").unwrap();
        let mut target_w: u32 = 1280;
        let mut target_h: u32 = 720;
        let mut last_poll = Instant::now();
        let mut phase: f32 = 0.0;
        let mut hdr_filter_active = false;
        let mut hdr_curve = "bt.2390".to_string();
        let mut audio_only_mode = false;

        'main_loop: loop {
            // 1. Drain commands
            while let Ok(cmd) = rx.try_recv() {
                match cmd {
                    Cmd::Open {
                        uri,
                        title,
                        start_sec,
                        loudnorm_override,
                        hint_hdr_dovi,
                    } => {
                        audio_chain.set_loudnorm_override(&lib, ctx, loudnorm_override);
                        if !is_gpu_hwnd {
                            let hdr_tag =
                                set_hdr_tonemap_filter(&lib, ctx, hint_hdr_dovi, &hdr_curve);
                            hdr_filter_active = hint_hdr_dovi && hdr_tag != "SDR";
                            snapshot.lock().hdr_mode = hdr_tag.to_string();
                        } else {
                            let _ = lib.set_property_str(ctx, "tone-mapping", &hdr_curve);
                            hdr_filter_active = false;
                            snapshot.lock().hdr_mode =
                                if hint_hdr_dovi { "GPU HDR".into() } else { "SDR".into() };
                        }
                        let _ = lib.set_property_str(
                            ctx,
                            "vid",
                            if audio_only_mode { "no" } else { "auto" },
                        );
                        if start_sec > 0.5 {
                            let _ = lib.set_property_str(ctx, "start", &format!("+{start_sec:.2}"));
                        } else {
                            let _ = lib.set_property_str(ctx, "start", "none");
                        }
                        let _ = lib.command(ctx, &["loadfile", &uri, "replace"]);
                        let _ = lib.set_property_str(ctx, "pause", "no");
                        let mut s = snapshot.lock();
                        s.has_media = true;
                        s.media_uri = uri.clone();
                        s.position_sec = start_sec;
                        s.pos_updated_at = Some(Instant::now());
                        s.media_title = title.unwrap_or_else(|| {
                            std::path::Path::new(&uri)
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or(uri)
                        });
                        s.playing = true;
                    }
                    Cmd::SetLoudnormOverride(ov) => {
                        audio_chain.set_loudnorm_override(&lib, ctx, ov);
                    }
                    Cmd::SetPause(p) => {
                        let _ = lib.set_property_str(ctx, "pause", if p { "yes" } else { "no" });
                        snapshot.lock().playing = !p;
                    }
                    Cmd::TogglePause => {
                        let cur_paused = lib.get_property_bool(ctx, "pause").unwrap_or(true);
                        let next = !cur_paused;
                        let _ = lib.set_property_str(ctx, "pause", if next { "yes" } else { "no" });
                        snapshot.lock().playing = !next;
                    }
                    Cmd::SeekAbs(sec) => {
                        let pos = format!("{sec:.3}");
                        let _ = lib.command(ctx, &["seek", &pos, "absolute"]);
                        let mut s = snapshot.lock();
                        s.position_sec = sec;
                        s.pos_updated_at = Some(Instant::now());
                    }
                    Cmd::SetVolume(pct) => {
                        audio_chain.apply_volume(&lib, ctx, pct);
                    }
                    Cmd::SetMute(m) => {
                        let _ = lib.set_property_str(ctx, "mute", if m { "yes" } else { "no" });
                        snapshot.lock().muted = m;
                    }
                    Cmd::SetNorm(mode) => {
                        audio_chain.apply_norm(&lib, ctx, mode);
                    }
                    Cmd::SetSpeed(spd) => {
                        let _ = lib.set_property_str(ctx, "speed", &format!("{spd:.2}"));
                    }
                    Cmd::SetHwdec(mode) => {
                        let effective = if is_gpu_hwnd && mode == "d3d11va-copy" {
                            "d3d11va"
                        } else {
                            mode.as_str()
                        };
                        let _ = lib.set_property_str(ctx, "hwdec", effective);
                        let mut s = snapshot.lock();
                        s.hwdec_pref = mode;
                        if let Some(hw) = lib.get_property_str(ctx, "hwdec-current") {
                            s.hwdec_current = if hw.is_empty() || hw == "no" {
                                "SW".into()
                            } else {
                                hw.to_uppercase()
                            };
                        }
                    }
                    Cmd::SetHdrTonemap(curve) => {
                        hdr_curve = curve.clone();
                        snapshot.lock().hdr_tonemap_curve = curve;
                        if is_gpu_hwnd {
                            let _ = lib.set_property_str(ctx, "tone-mapping", &hdr_curve);
                        } else if hdr_filter_active {
                            let tag = set_hdr_tonemap_filter(&lib, ctx, true, &hdr_curve);
                            snapshot.lock().hdr_mode = tag.to_string();
                        }
                    }
                    Cmd::SetAudioOnly(enabled) => {
                        audio_only_mode = enabled;
                        let _ = lib.set_property_str(ctx, "vid", if enabled { "no" } else { "auto" });
                        if enabled {
                            *latest_frame.lock() = None;
                        }
                    }
                    Cmd::AddSubtitle(path) => {
                        let _ = lib.command(ctx, &["sub-add", &path, "select"]);
                    }
                    Cmd::SetSubDelay(sec) => {
                        let _ = lib.set_property_str(ctx, "sub-delay", &format!("{sec:.2}"));
                    }
                    Cmd::ClearSubtitles => {
                        let _ = lib.command(ctx, &["sub-remove"]);
                        let _ = lib.set_property_str(ctx, "sub-delay", "0");
                    }
                    Cmd::SetGlslShaders(list) => {
                        if list.trim().is_empty() {
                            let _ = lib.command(ctx, &["change-list", "glsl-shaders", "clr", ""]);
                        } else {
                            let _ = lib.set_property_str(ctx, "glsl-shaders", &list);
                        }
                    }
                    Cmd::ScreenshotToFile(path) => {
                        let _ = lib.command(ctx, &["screenshot-to-file", &path, "video"]);
                    }
                    Cmd::SetRenderSize(w, h) => {
                        target_w = (w / 16).max(20) * 16;
                        target_h = (h / 2).max(90) * 2;
                    }
                    Cmd::Stop => {
                        let _ = lib.command(ctx, &["stop"]);
                        if !is_gpu_hwnd {
                            let _ = set_hdr_tonemap_filter(&lib, ctx, false, &hdr_curve);
                        }
                        hdr_filter_active = false;
                        let mut s = snapshot.lock();
                        s.has_media = false;
                        s.playing = false;
                        s.position_sec = 0.0;
                        s.pos_updated_at = None;
                        s.hdr_mode = "SDR".into();
                        *latest_frame.lock() = None;
                    }
                    Cmd::Shutdown => break 'main_loop,
                }
            }

            // 2. Drain mpv events (8ms cadence)
            let ev_ptr = (lib.mpv_wait_event)(ctx, 0.008);
            if !ev_ptr.is_null() {
                let ev = &*ev_ptr;
                match ev.event_id {
                    MPV_EVENT_SHUTDOWN => break 'main_loop,
                    MPV_EVENT_PLAYBACK_RESTART => {
                        audio_chain.on_playback_restart(&lib, ctx);
                    }
                    MPV_EVENT_FILE_LOADED => {
                        let _ = lib.set_property_str(ctx, "start", "none");
                        let gamma = lib
                            .get_property_str(ctx, "video-params/gamma")
                            .unwrap_or_default()
                            .to_ascii_lowercase();
                        let cm = lib
                            .get_property_str(ctx, "video-params/colormatrix")
                            .unwrap_or_default()
                            .to_ascii_lowercase();
                        let prim = lib
                            .get_property_str(ctx, "video-params/primaries")
                            .unwrap_or_default()
                            .to_ascii_lowercase();
                        let is_dovi = cm.contains("dolbyvision") || gamma.contains("dolby");
                        let is_hdr = is_dovi
                            || gamma == "pq"
                            || gamma == "hlg"
                            || gamma.contains("smpte2084")
                            || prim == "bt.2020";

                        let hdr_label = if is_gpu_hwnd {
                            if is_dovi {
                                "DoVi GPU"
                            } else if is_hdr {
                                "HDR GPU"
                            } else {
                                "SDR"
                            }
                        } else if is_hdr {
                            if !hdr_filter_active {
                                let applied = set_hdr_tonemap_filter(&lib, ctx, true, &hdr_curve);
                                hdr_filter_active = applied != "SDR";
                            }
                            if is_dovi {
                                "DoVi→SDR"
                            } else {
                                "HDR→SDR"
                            }
                        } else {
                            if hdr_filter_active {
                                let _ = set_hdr_tonemap_filter(&lib, ctx, false, &hdr_curve);
                                hdr_filter_active = false;
                            }
                            "SDR"
                        };

                        let mut s = snapshot.lock();
                        s.has_media = true;
                        s.hdr_mode = hdr_label.to_string();
                        if let Some(d) = lib.get_property_f64(ctx, "duration") {
                            s.duration_sec = d;
                        }
                        if let Some(vc) = lib.get_property_str(ctx, "video-codec") {
                            s.video_codec = vc;
                        }
                        if let Some(ac) = lib.get_property_str(ctx, "audio-codec-name") {
                            s.audio_codec = ac.to_uppercase();
                        }
                        if let Some(hw) = lib.get_property_str(ctx, "hwdec-current") {
                            s.hwdec_current = if hw.is_empty() || hw == "no" {
                                "SW".into()
                            } else {
                                hw.to_uppercase()
                            };
                        }
                        if let Some(w) = lib.get_property_i64(ctx, "width") {
                            s.video_width = w;
                        }
                        if let Some(h) = lib.get_property_i64(ctx, "height") {
                            s.video_height = h;
                        }
                    }
                    _ => {}
                }
            }

            // 3. Render SW video frame when libmpv signals update (skipped in audio-only & GPU HWND mode)
            if !is_gpu_hwnd
                && !audio_only_mode
                && !render_ctx.is_null()
                && wake_flag.0.swap(false, Ordering::AcqRel)
            {
                let flags = (lib.mpv_render_context_update)(render_ctx);
                if (flags & MPV_RENDER_UPDATE_FRAME) != 0 {
                    let w = target_w;
                    let h = target_h;
                    let stride = (w as usize) * 4;
                    let mut buf = vec![0u8; stride * (h as usize)];
                    let mut size: [c_int; 2] = [w as c_int, h as c_int];
                    let mut stride_val: usize = stride;

                    let mut params = [
                        mpv_render_param {
                            type_: MPV_RENDER_PARAM_SW_SIZE,
                            data: size.as_mut_ptr() as *mut c_void,
                        },
                        mpv_render_param {
                            type_: MPV_RENDER_PARAM_SW_FORMAT,
                            data: sw_format.as_ptr() as *mut c_void,
                        },
                        mpv_render_param {
                            type_: MPV_RENDER_PARAM_SW_STRIDE,
                            data: (&mut stride_val as *mut usize) as *mut c_void,
                        },
                        mpv_render_param {
                            type_: MPV_RENDER_PARAM_SW_POINTER,
                            data: buf.as_mut_ptr() as *mut c_void,
                        },
                        mpv_render_param {
                            type_: MPV_RENDER_PARAM_INVALID,
                            data: std::ptr::null_mut(),
                        },
                    ];

                    let rc = (lib.mpv_render_context_render)(render_ctx, params.as_mut_ptr());
                    (lib.mpv_render_context_report_swap)(render_ctx);
                    if rc >= 0 {
                        for px in buf.chunks_exact_mut(4) {
                            px[3] = 0xFF;
                        }
                        let seq = frame_seq.fetch_add(1, Ordering::AcqRel) + 1;
                        *latest_frame.lock() = Some(VideoFrame {
                            width: w,
                            height: h,
                            bgra: buf,
                            seq,
                        });
                    }
                }
            }

            // 4. Refresh telemetry snapshot ~20Hz
            if last_poll.elapsed() >= Duration::from_millis(50) {
                last_poll = Instant::now();
                phase += 0.22;
                let mut s = snapshot.lock();
                if s.has_media {
                    if let Some(pos) = lib.get_property_f64(ctx, "time-pos") {
                        s.position_sec = pos;
                        s.pos_updated_at = Some(Instant::now());
                    }
                    if let Some(dur) = lib.get_property_f64(ctx, "duration") {
                        s.duration_sec = dur;
                    }
                    if let Some(paused) = lib.get_property_bool(ctx, "pause") {
                        s.playing = !paused;
                    }
                    if let Some(fps) = lib
                        .get_property_f64(ctx, "estimated-vf-fps")
                        .or_else(|| lib.get_property_f64(ctx, "container-fps"))
                    {
                        s.fps = fps;
                    }
                    if let Some(br) = lib.get_property_f64(ctx, "video-bitrate") {
                        s.bitrate_kbps = br / 1000.0;
                    }
                }
                let gain_scale = ((s.volume_pct as f32) / 150.0).clamp(0.15, 1.35);
                let active = if s.playing { 1.0f32 } else { 0.12f32 };
                for (i, bar) in s.level_bars.iter_mut().enumerate() {
                    let x = i as f32 * 0.42;
                    let wave = (phase + x).sin() * 0.32
                        + (phase * 1.7 - x * 0.8).cos() * 0.24
                        + (phase * 0.6 + x * 1.3).sin() * 0.16;
                    let envelope = 1.0 - ((i as f32 - 11.5).abs() / 16.0);
                    let target = ((0.42 + wave) * envelope * gain_scale * active).clamp(0.08, 1.0);
                    *bar = *bar * 0.45 + target * 0.55;
                }
            }
        }

        if !render_ctx.is_null() {
            (lib.mpv_render_context_free)(render_ctx);
        }
        drop(wake_flag);
        (lib.mpv_terminate_destroy)(ctx);
    }
}

unsafe fn set_hdr_tonemap_filter(
    lib: &MpvLib,
    ctx: *mut mpv_handle,
    enable: bool,
    curve: &str,
) -> &'static str {
    let _ = lib.command(ctx, &["vf", "remove", "@pilinara_hdr"]);
    if !enable {
        return "SDR";
    }
    let safe_curve = match curve {
        "hable" => "hable",
        "clip" => "clip",
        _ => "bt.2390",
    };
    let placebo = format!(
        "@pilinara_hdr:lavfi=[libplacebo=format=yuv420p:colorspace=bt709:color_primaries=bt709:color_trc=bt709:tonemapping={safe_curve}:gamut_mode=perceptual:apply_dolbyvision=1:apply_filmgrain=0]"
    );
    if lib.command(ctx, &["vf", "pre", &placebo]) >= 0 {
        return "HDR→SDR";
    }
    let z_tm = if safe_curve == "clip" { "clip" } else { "hable" };
    let zscale = format!(
        "@pilinara_hdr:lavfi=[zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap={z_tm}:desat=0,zscale=t=bt709:m=bt709:r=tv,format=yuv420p]"
    );
    if lib.command(ctx, &["vf", "pre", &zscale]) >= 0 {
        return "HDR→SDR";
    }
    "SDR"
}
