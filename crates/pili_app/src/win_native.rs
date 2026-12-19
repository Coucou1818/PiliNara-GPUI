//! Native Windows desktop integration layer for PiliNara-GPUI:
//! - Follow Windows light/dark theme (`AppsUseLightTheme` registry key)
//! - System Tray (`Shell_NotifyIconW`) with context menu and restore/hide
//! - WinRT `SystemMediaTransportControls` (SMTC) hardware media keys & OS overlay
//! - Always-on-top Mini-Player / PiP (`SetWindowPos` `HWND_TOPMOST`)
//! - Borderless Aero Snap (`SetWindowSubclass`: `WM_NCHITTEST` + `WM_GETMINMAXINFO`)
//! - WinRT `Windows.Media.Ocr` pause-frame OCR (BGRA buffer -> recognized text)
//! - Child `HWND` surface host for optional zero-copy `libmpv` `vo=gpu` + `d3d11` + Anime4K

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::OnceLock;
use std::thread;

use parking_lot::Mutex;
use windows::core::{w, HSTRING};
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton,
};
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, HBRUSH, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::System::WinRT::{
    ISystemMediaTransportControlsInterop, RoInitialize, RO_INIT_MULTITHREADED,
};
use windows::Win32::UI::Shell::{
    DefSubclassProc, SetWindowSubclass, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP,
    NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetMessageW, GetWindowPlacement, GetWindowRect, IsZoomed,
    LoadIconW, PostMessageW, RegisterClassW, SetForegroundWindow, SetWindowPlacement, SetWindowPos,
    ShowWindow, TrackPopupMenu, TranslateMessage, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT,
    HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, HWND_NOTOPMOST, HWND_TOPMOST,
    IDI_APPLICATION, MF_SEPARATOR, MF_STRING, MINMAXINFO, MSG, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_RESTORE, SW_SHOW, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, WINDOWPLACEMENT, WM_APP, WM_COMMAND, WM_GETMINMAXINFO, WM_LBUTTONDBLCLK,
    WM_NCHITTEST, WM_QUIT, WM_RBUTTONUP, WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
    WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

const WM_TRAY_ICON: u32 = WM_APP + 0x41;
const CMD_TRAY_SHOW: usize = 1001;
const CMD_TRAY_PLAY_PAUSE: usize = 1002;
const CMD_TRAY_NEXT: usize = 1003;
const CMD_TRAY_PREV: usize = 1004;
const CMD_TRAY_LISTEN: usize = 1005;
const CMD_TRAY_QUIT: usize = 1006;

const AERO_SUBCLASS_ID: usize = 0x5049_4C49;

/// Commands delivered from the Windows tray menu or SMTC hardware media keys into `PiliApp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeCommand {
    ShowWindow,
    TogglePlayPause,
    Play,
    Pause,
    Next,
    Prev,
    OpenListenMode,
    QuitApp,
}

static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
static CHILD_VIDEO_HWND: AtomicIsize = AtomicIsize::new(0);
static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
static SUBCLASS_INSTALLED: AtomicBool = AtomicBool::new(false);
static TRAY_STARTED: AtomicBool = AtomicBool::new(false);
static FULLSCREEN_HINT: AtomicBool = AtomicBool::new(false);

pub fn set_fullscreen_hint(enabled: bool) {
    FULLSCREEN_HINT.store(enabled, Ordering::Release);
}
static SAVED_PLACEMENT: Mutex<Option<(RECT, bool)>> = Mutex::new(None);
static CMD_QUEUE: OnceLock<Mutex<VecDeque<NativeCommand>>> = OnceLock::new();
static SMTC_STATE: OnceLock<Mutex<Option<SmtcHandle>>> = OnceLock::new();
static SMTC_LAST: Mutex<(String, String, bool, bool)> = Mutex::new((String::new(), String::new(), false, false));

struct SmtcHandle {
    controls: SystemMediaTransportControls,
}

// WinRT Agile SMTC controls are safely accessed behind our Mutex for metadata updates.
unsafe impl Send for SmtcHandle {}

fn cmd_queue() -> &'static Mutex<VecDeque<NativeCommand>> {
    CMD_QUEUE.get_or_init(|| Mutex::new(VecDeque::new()))
}

fn push_cmd(cmd: NativeCommand) {
    cmd_queue().lock().push_back(cmd);
}

/// Drains queued native events (tray menu clicks, SMTC media key presses) on the GPUI tick thread.
pub fn drain_commands() -> Vec<NativeCommand> {
    let mut q = cmd_queue().lock();
    q.drain(..).collect()
}

/// Reads Windows personalization setting `AppsUseLightTheme` (`true` = light, `false` = dark).
pub fn is_system_light_theme() -> bool {
    unsafe {
        let mut data: u32 = 1;
        let mut size: u32 = std::mem::size_of::<u32>() as u32;
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut data as *mut u32).cast()),
            Some(&mut size),
        );
        if status.is_ok() {
            data != 0
        } else {
            true
        }
    }
}

/// Stores the main GPUI window `HWND` and optionally installs Aero Snap + Tray + SMTC.
pub fn register_main_hwnd(hwnd_raw: isize, enable_aero_snap: bool) {
    if hwnd_raw == 0 {
        return;
    }
    MAIN_HWND.store(hwnd_raw, Ordering::Release);
    if enable_aero_snap {
        install_aero_snap(hwnd_raw);
    }
    ensure_tray_thread();
    ensure_smtc(hwnd_raw);
}

pub fn main_hwnd() -> isize {
    MAIN_HWND.load(Ordering::Acquire)
}

/// Hides the main window into the Windows system tray.
pub fn hide_main_window() {
    let raw = main_hwnd();
    if raw != 0 {
        unsafe {
            let _ = ShowWindow(HWND(raw as *mut _), SW_HIDE);
        }
    }
}

/// Restores and brings the main window to the foreground.
pub fn show_main_window() {
    let raw = main_hwnd();
    if raw != 0 {
        unsafe {
            let hwnd = HWND(raw as *mut _);
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

/// Toggles always-on-top compact Mini-Player / PiP window geometry and restores original bounds on exit.
pub fn set_mini_pip_window(enabled: bool) {
    let raw = main_hwnd();
    if raw == 0 {
        return;
    }
    unsafe {
        let hwnd = HWND(raw as *mut _);
        if enabled {
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect).is_ok() {
                let mut wp = WINDOWPLACEMENT {
                    length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                let was_max = GetWindowPlacement(hwnd, &mut wp).is_ok() && wp.showCmd == 3;
                *SAVED_PLACEMENT.lock() = Some((rect, was_max));
            }
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let (x, y) = if GetMonitorInfoW(mon, &mut mi).as_bool() {
                (mi.rcWork.right - 460 - 24, mi.rcWork.bottom - 270 - 24)
            } else {
                (100, 100)
            };
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, 460, 270, SWP_NOACTIVATE);
        } else {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_NOTOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            if let Some((r, was_max)) = SAVED_PLACEMENT.lock().take() {
                let w = (r.right - r.left).max(1020);
                let h = (r.bottom - r.top).max(640);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    r.left,
                    r.top,
                    w,
                    h,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                if was_max {
                    let wp = WINDOWPLACEMENT {
                        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                        showCmd: 3, // SW_SHOWMAXIMIZED
                        ..Default::default()
                    };
                    let _ = SetWindowPlacement(hwnd, &wp);
                }
            }
        }
    }
}

/// Safely installs `SetWindowSubclass` for frameless border resize hit-testing & taskbar-safe maximize bounds.
fn install_aero_snap(hwnd_raw: isize) {
    if SUBCLASS_INSTALLED.swap(true, Ordering::AcqRel) {
        return;
    }
    unsafe {
        let hwnd = HWND(hwnd_raw as *mut _);
        let _ = SetWindowSubclass(hwnd, Some(aero_snap_proc), AERO_SUBCLASS_ID, 0);
    }
}

unsafe extern "system" fn aero_snap_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match msg {
        WM_GETMINMAXINFO => {
            let ret = DefSubclassProc(hwnd, msg, wparam, lparam);
            let mmi = lparam.0 as *mut MINMAXINFO;
            if !mmi.is_null() {
                let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(mon, &mut mi).as_bool() {
                    let target = if FULLSCREEN_HINT.load(Ordering::Acquire) {
                        mi.rcMonitor
                    } else {
                        mi.rcWork
                    };
                    let monitor = mi.rcMonitor;
                    (*mmi).ptMaxPosition.x = target.left - monitor.left;
                    (*mmi).ptMaxPosition.y = target.top - monitor.top;
                    (*mmi).ptMaxSize.x = target.right - target.left;
                    (*mmi).ptMaxSize.y = target.bottom - target.top;
                }
            }
            ret
        }
        WM_NCHITTEST => {
            let ret = DefSubclassProc(hwnd, msg, wparam, lparam);
            if ret.0 == HTCLIENT as isize && !IsZoomed(hwnd).as_bool() {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let mut r = RECT::default();
                if GetWindowRect(hwnd, &mut r).is_ok() {
                    let border = 6;
                    let left = x >= r.left && x < r.left + border;
                    let right = x <= r.right && x > r.right - border;
                    let top = y >= r.top && y < r.top + border;
                    let bottom = y <= r.bottom && y > r.bottom - border;
                    if top && left {
                        return LRESULT(HTTOPLEFT as isize);
                    }
                    if top && right {
                        return LRESULT(HTTOPRIGHT as isize);
                    }
                    if bottom && left {
                        return LRESULT(HTBOTTOMLEFT as isize);
                    }
                    if bottom && right {
                        return LRESULT(HTBOTTOMRIGHT as isize);
                    }
                    if left {
                        return LRESULT(HTLEFT as isize);
                    }
                    if right {
                        return LRESULT(HTRIGHT as isize);
                    }
                    if top {
                        return LRESULT(HTTOP as isize);
                    }
                    if bottom {
                        return LRESULT(HTBOTTOM as isize);
                    }
                }
            }
            ret
        }
        _ => DefSubclassProc(hwnd, msg, wparam, lparam),
    }
}

/// Spawns a dedicated lightweight Win32 message thread hosting the System Tray icon & menu.
fn ensure_tray_thread() {
    if TRAY_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let _ = thread::Builder::new()
        .name("pili-tray-loop".into())
        .spawn(|| unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let class_name = w!("BiliPawGpuTrayClass");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(tray_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);
            let Ok(hwnd) = CreateWindowExW(
                Default::default(),
                class_name,
                w!("BiliPawTrayHost"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinst.into()),
                None,
            ) else {
                return;
            };
            TRAY_HWND.store(hwnd.0 as isize, Ordering::Release);

            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_TRAY_ICON,
                hIcon: LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
                ..Default::default()
            };
            set_nid_tip(&mut nid, "BiliPaw — Rust + GPUI");
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).into() {
                if msg.message == WM_QUIT {
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            let _ = DestroyWindow(hwnd);
        });
}

fn set_nid_tip(nid: &mut NOTIFYICONDATAW, text: &str) {
    nid.szTip.fill(0);
    for (dst, src) in nid.szTip.iter_mut().take(127).zip(text.encode_utf16()) {
        *dst = src;
    }
}

pub fn update_tray_tooltip(text: &str) {
    let raw = TRAY_HWND.load(Ordering::Acquire);
    if raw == 0 {
        return;
    }
    unsafe {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: HWND(raw as *mut _),
            uID: 1,
            uFlags: NIF_TIP,
            ..Default::default()
        };
        set_nid_tip(&mut nid, text);
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

pub fn shutdown_tray() {
    let raw = TRAY_HWND.swap(0, Ordering::AcqRel);
    if raw != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(raw as *mut _)), WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_TRAY_ICON {
        let ev = lparam.0 as u32;
        if ev == WM_LBUTTONDBLCLK {
            push_cmd(NativeCommand::ShowWindow);
            show_main_window();
            return LRESULT(0);
        }
        if ev == WM_RBUTTONUP {
            if let Ok(menu) = CreatePopupMenu() {
                let _ = AppendMenuW(menu, MF_STRING, CMD_TRAY_SHOW, w!("显示 BiliPaw 主窗口"));
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
                let _ = AppendMenuW(menu, MF_STRING, CMD_TRAY_PLAY_PAUSE, w!("播放 / 暂停"));
                let _ = AppendMenuW(menu, MF_STRING, CMD_TRAY_PREV, w!("上一条 / 上一集"));
                let _ = AppendMenuW(menu, MF_STRING, CMD_TRAY_NEXT, w!("下一条 / 下一集"));
                let _ = AppendMenuW(menu, MF_STRING, CMD_TRAY_LISTEN, w!("切换到「听视频」"));
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
                let _ = AppendMenuW(menu, MF_STRING, CMD_TRAY_QUIT, w!("彻底退出"));

                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                let _ = SetForegroundWindow(hwnd);
                let selected = TrackPopupMenu(
                    menu,
                    TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
                    pt.x,
                    pt.y,
                    Some(0),
                    hwnd,
                    None,
                );
                let _ = DestroyMenu(menu);
                let cmd_id = selected.0 as usize;
                match cmd_id {
                    CMD_TRAY_SHOW => {
                        show_main_window();
                        push_cmd(NativeCommand::ShowWindow);
                    }
                    CMD_TRAY_PLAY_PAUSE => push_cmd(NativeCommand::TogglePlayPause),
                    CMD_TRAY_PREV => push_cmd(NativeCommand::Prev),
                    CMD_TRAY_NEXT => push_cmd(NativeCommand::Next),
                    CMD_TRAY_LISTEN => {
                        show_main_window();
                        push_cmd(NativeCommand::OpenListenMode);
                    }
                    CMD_TRAY_QUIT => {
                        push_cmd(NativeCommand::QuitApp);
                    }
                    _ => {}
                }
            }
            return LRESULT(0);
        }
    }
    if msg == WM_COMMAND {
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// Initializes WinRT `SystemMediaTransportControls` for Windows hardware media keys & overlay.
fn ensure_smtc(hwnd_raw: isize) {
    let slot = SMTC_STATE.get_or_init(|| Mutex::new(None));
    let mut guard = slot.lock();
    if guard.is_some() {
        return;
    }
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        let Ok(interop) = windows::core::factory::<
            SystemMediaTransportControls,
            ISystemMediaTransportControlsInterop,
        >() else {
            return;
        };
        let Ok(controls) =
            interop.GetForWindow::<SystemMediaTransportControls>(HWND(hwnd_raw as *mut _))
        else {
            return;
        };
        let _ = controls.SetIsEnabled(true);
        let _ = controls.SetIsPlayEnabled(true);
        let _ = controls.SetIsPauseEnabled(true);
        let _ = controls.SetIsNextEnabled(true);
        let _ = controls.SetIsPreviousEnabled(true);

        let handler = windows::Foundation::TypedEventHandler::new(
            |_sender: windows::core::Ref<'_, SystemMediaTransportControls>,
             args: windows::core::Ref<
                '_,
                windows::Media::SystemMediaTransportControlsButtonPressedEventArgs,
            >| {
                if let Some(a) = args.as_ref() {
                    if let Ok(btn) = a.Button() {
                        match btn {
                            SystemMediaTransportControlsButton::Play => push_cmd(NativeCommand::Play),
                            SystemMediaTransportControlsButton::Pause => {
                                push_cmd(NativeCommand::Pause)
                            }
                            SystemMediaTransportControlsButton::Next => push_cmd(NativeCommand::Next),
                            SystemMediaTransportControlsButton::Previous => {
                                push_cmd(NativeCommand::Prev)
                            }
                            _ => {}
                        }
                    }
                }
                Ok(())
            },
        );
        let _ = controls.ButtonPressed(&handler);
        *guard = Some(SmtcHandle { controls });
    }
}

/// Updates Windows SMTC overlay metadata and playback status (throttled when unchanged).
pub fn update_smtc(enabled: bool, title: &str, artist: &str, has_media: bool, playing: bool) {
    let key = (title.to_string(), artist.to_string(), has_media, playing);
    {
        let mut last = SMTC_LAST.lock();
        if *last == key && enabled {
            return;
        }
        *last = key;
    }
    let Some(slot) = SMTC_STATE.get() else {
        return;
    };
    let guard = slot.lock();
    let Some(smtc) = guard.as_ref() else {
        return;
    };
    let c = &smtc.controls;
    let _ = c.SetIsEnabled(enabled && has_media);
    if !enabled || !has_media {
        let _ = c.SetPlaybackStatus(MediaPlaybackStatus::Stopped);
        return;
    }
    let _ = c.SetPlaybackStatus(if playing {
        MediaPlaybackStatus::Playing
    } else {
        MediaPlaybackStatus::Paused
    });
    if let Ok(updater) = c.DisplayUpdater() {
        let _ = updater.SetType(MediaPlaybackType::Video);
        if let Ok(music) = updater.MusicProperties() {
            let _ = music.SetTitle(&HSTRING::from(title));
            let _ = music.SetArtist(&HSTRING::from(artist));
        }
        let _ = updater.Update();
    }
}

/// Creates or returns the native Win32 child `HWND` hosted inside the GPUI main window
/// for optional zero-copy `libmpv` `vo=gpu` + `gpu-api=d3d11` + Anime4K rendering.
pub fn ensure_video_child_hwnd() -> Option<isize> {
    let cur = CHILD_VIDEO_HWND.load(Ordering::Acquire);
    if cur != 0 {
        return Some(cur);
    }
    let parent_raw = main_hwnd();
    if parent_raw == 0 {
        return None;
    }
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let class_name = w!("BiliPawMpvChildClass");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(video_child_wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: class_name,
            hbrBackground: HBRUSH::default(),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        let Ok(child) = CreateWindowExW(
            Default::default(),
            class_name,
            w!("BiliPawMpvSurface"),
            WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            100,
            100,
            Some(HWND(parent_raw as *mut _)),
            None,
            Some(hinst.into()),
            None,
        ) else {
            return None;
        };
        let raw = child.0 as isize;
        CHILD_VIDEO_HWND.store(raw, Ordering::Release);
        Some(raw)
    }
}

/// Updates visibility & pixel bounds of the zero-copy child video `HWND` (hides cleanly on overlays/route exit).
pub fn sync_video_child_hwnd(visible: bool, x: i32, y: i32, w: i32, h: i32) {
    let raw = CHILD_VIDEO_HWND.load(Ordering::Acquire);
    if raw == 0 {
        return;
    }
    unsafe {
        let child = HWND(raw as *mut _);
        if visible && w > 8 && h > 8 {
            let _ = SetWindowPos(child, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = ShowWindow(child, SW_SHOW);
        } else {
            let _ = ShowWindow(child, SW_HIDE);
        }
    }
}

#[allow(dead_code)]
pub fn video_child_hwnd() -> isize {
    CHILD_VIDEO_HWND.load(Ordering::Acquire)
}

/// Runs Windows native WinRT `Windows.Media.Ocr` on a BGRA8 frame buffer on a background thread.
pub fn recognize_bgra_ocr(width: u32, height: u32, bgra: &[u8]) -> Result<String, String> {
    if width == 0 || height == 0 || bgra.len() < (width as usize * height as usize * 4) {
        return Err("无效的视频帧数据".into());
    }
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .map_err(|e| format!("初始化 Windows OCR 引擎失败：{e}"))?;
    let writer = DataWriter::new().map_err(|e| format!("创建 OCR 缓冲区失败：{e}"))?;
    writer
        .WriteBytes(bgra)
        .map_err(|e| format!("写入 OCR 像素失败：{e}"))?;
    let ibuf = writer
        .DetachBuffer()
        .map_err(|e| format!("分离 OCR 缓冲区失败：{e}"))?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &ibuf,
        BitmapPixelFormat::Bgra8,
        width as i32,
        height as i32,
    )
    .map_err(|e| format!("构建 SoftwareBitmap 失败：{e}"))?;
    let op = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| format!("启动 OCR 识别失败：{e}"))?;
    let result = op
        .get()
        .map_err(|e| format!("等待 OCR 识别结果失败：{e}"))?;
    let mut lines = Vec::new();
    if let Ok(list) = result.Lines() {
        let n = list.Size().unwrap_or(0);
        for i in 0..n {
            if let Ok(line) = list.GetAt(i) {
                if let Ok(txt) = line.Text() {
                    let s = txt.to_string_lossy();
                    if !s.trim().is_empty() {
                        lines.push(s);
                    }
                }
            }
        }
    }
    if lines.is_empty() {
        let fallback = result.Text().map(|t| t.to_string_lossy()).unwrap_or_default();
        if fallback.trim().is_empty() {
            Ok(String::new())
        } else {
            Ok(fallback)
        }
    } else {
        Ok(lines.join("\n"))
    }
}

/// Ensures unused imports warnings never appear if future extensions call `WS_VISIBLE`.
unsafe extern "system" fn video_child_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

#[allow(dead_code)]
const _KEEP_WS_VISIBLE: u32 = WS_VISIBLE.0;
