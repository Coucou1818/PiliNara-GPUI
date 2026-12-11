#![allow(non_camel_case_types, dead_code)]

use libloading::{Library, Symbol};
use std::ffi::{c_char, c_double, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};

pub const MPV_FORMAT_FLAG: c_int = 3;
pub const MPV_FORMAT_INT64: c_int = 4;
pub const MPV_FORMAT_DOUBLE: c_int = 5;

pub const MPV_EVENT_NONE: c_int = 0;
pub const MPV_EVENT_SHUTDOWN: c_int = 1;
pub const MPV_EVENT_END_FILE: c_int = 7;
pub const MPV_EVENT_FILE_LOADED: c_int = 8;
pub const MPV_EVENT_PLAYBACK_RESTART: c_int = 21;

pub const MPV_RENDER_PARAM_INVALID: c_int = 0;
pub const MPV_RENDER_PARAM_API_TYPE: c_int = 1;
pub const MPV_RENDER_PARAM_SW_SIZE: c_int = 17;
pub const MPV_RENDER_PARAM_SW_FORMAT: c_int = 18;
pub const MPV_RENDER_PARAM_SW_STRIDE: c_int = 19;
pub const MPV_RENDER_PARAM_SW_POINTER: c_int = 20;

pub const MPV_RENDER_UPDATE_FRAME: u64 = 1 << 0;

#[repr(C)]
pub struct mpv_handle {
    _private: [u8; 0],
}

#[repr(C)]
pub struct mpv_render_context {
    _private: [u8; 0],
}

#[repr(C)]
pub struct mpv_event {
    pub event_id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct mpv_render_param {
    pub type_: c_int,
    pub data: *mut c_void,
}

pub type MpvRenderUpdateFn = unsafe extern "C" fn(*mut c_void);

type FnMpvCreate = unsafe extern "C" fn() -> *mut mpv_handle;
type FnMpvInitialize = unsafe extern "C" fn(*mut mpv_handle) -> c_int;
type FnMpvTerminateDestroy = unsafe extern "C" fn(*mut mpv_handle);
type FnMpvSetOptionString =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int;
type FnMpvSetPropertyString =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int;
type FnMpvGetPropertyString = unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> *mut c_char;
type FnMpvGetProperty =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, c_int, *mut c_void) -> c_int;
type FnMpvFree = unsafe extern "C" fn(*mut c_void);
type FnMpvCommand = unsafe extern "C" fn(*mut mpv_handle, *const *const c_char) -> c_int;
type FnMpvWaitEvent = unsafe extern "C" fn(*mut mpv_handle, c_double) -> *mut mpv_event;
type FnMpvWakeup = unsafe extern "C" fn(*mut mpv_handle);
type FnMpvErrorString = unsafe extern "C" fn(c_int) -> *const c_char;

type FnRenderContextCreate = unsafe extern "C" fn(
    *mut *mut mpv_render_context,
    *mut mpv_handle,
    *mut mpv_render_param,
) -> c_int;
type FnRenderContextSetUpdateCb =
    unsafe extern "C" fn(*mut mpv_render_context, MpvRenderUpdateFn, *mut c_void);
type FnRenderContextUpdate = unsafe extern "C" fn(*mut mpv_render_context) -> u64;
type FnRenderContextRender =
    unsafe extern "C" fn(*mut mpv_render_context, *mut mpv_render_param) -> c_int;
type FnRenderContextReportSwap = unsafe extern "C" fn(*mut mpv_render_context);
type FnRenderContextFree = unsafe extern "C" fn(*mut mpv_render_context);

pub struct MpvLib {
    _lib: Library,
    pub mpv_create: FnMpvCreate,
    pub mpv_initialize: FnMpvInitialize,
    pub mpv_terminate_destroy: FnMpvTerminateDestroy,
    pub mpv_set_option_string: FnMpvSetOptionString,
    pub mpv_set_property_string: FnMpvSetPropertyString,
    pub mpv_get_property_string: FnMpvGetPropertyString,
    pub mpv_get_property: FnMpvGetProperty,
    pub mpv_free: FnMpvFree,
    pub mpv_command: FnMpvCommand,
    pub mpv_wait_event: FnMpvWaitEvent,
    pub mpv_wakeup: FnMpvWakeup,
    pub mpv_error_string: FnMpvErrorString,
    pub mpv_render_context_create: FnRenderContextCreate,
    pub mpv_render_context_set_update_callback: FnRenderContextSetUpdateCb,
    pub mpv_render_context_update: FnRenderContextUpdate,
    pub mpv_render_context_render: FnRenderContextRender,
    pub mpv_render_context_report_swap: FnRenderContextReportSwap,
    pub mpv_render_context_free: FnRenderContextFree,
}

unsafe impl Send for MpvLib {}
unsafe impl Sync for MpvLib {}

impl MpvLib {
    pub fn load() -> Result<(Self, PathBuf), String> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("libmpv-2.dll"));
                candidates.push(dir.join("assets").join("libmpv-2.dll"));
                // Also check workspace root when running via `cargo run` from target/debug
                if let Some(parent2) = dir.parent().and_then(|p| p.parent()) {
                    candidates.push(parent2.join("assets").join("libmpv-2.dll"));
                }
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("libmpv-2.dll"));
            candidates.push(cwd.join("assets").join("libmpv-2.dll"));
        }
        candidates.push(PathBuf::from("libmpv-2.dll"));

        let mut last_err = String::new();
        for path in candidates {
            if path.components().count() > 1 && !path.exists() {
                continue;
            }
            match unsafe { Self::load_from(&path) } {
                Ok(lib) => return Ok((lib, path)),
                Err(e) => last_err = format!("{}: {}", path.display(), e),
            }
        }
        Err(format!("未能加载 libmpv-2.dll（{}）", last_err))
    }

    unsafe fn load_from(path: &Path) -> Result<Self, String> {
        let lib = Library::new(path).map_err(|e| e.to_string())?;
        macro_rules! sym {
            ($name:ident, $ty:ty) => {{
                let s: Symbol<$ty> = lib
                    .get(concat!(stringify!($name), "\0").as_bytes())
                    .map_err(|e| format!("missing {}: {}", stringify!($name), e))?;
                *s
            }};
        }
        Ok(Self {
            mpv_create: sym!(mpv_create, FnMpvCreate),
            mpv_initialize: sym!(mpv_initialize, FnMpvInitialize),
            mpv_terminate_destroy: sym!(mpv_terminate_destroy, FnMpvTerminateDestroy),
            mpv_set_option_string: sym!(mpv_set_option_string, FnMpvSetOptionString),
            mpv_set_property_string: sym!(mpv_set_property_string, FnMpvSetPropertyString),
            mpv_get_property_string: sym!(mpv_get_property_string, FnMpvGetPropertyString),
            mpv_get_property: sym!(mpv_get_property, FnMpvGetProperty),
            mpv_free: sym!(mpv_free, FnMpvFree),
            mpv_command: sym!(mpv_command, FnMpvCommand),
            mpv_wait_event: sym!(mpv_wait_event, FnMpvWaitEvent),
            mpv_wakeup: sym!(mpv_wakeup, FnMpvWakeup),
            mpv_error_string: sym!(mpv_error_string, FnMpvErrorString),
            mpv_render_context_create: sym!(mpv_render_context_create, FnRenderContextCreate),
            mpv_render_context_set_update_callback: sym!(
                mpv_render_context_set_update_callback,
                FnRenderContextSetUpdateCb
            ),
            mpv_render_context_update: sym!(mpv_render_context_update, FnRenderContextUpdate),
            mpv_render_context_render: sym!(mpv_render_context_render, FnRenderContextRender),
            mpv_render_context_report_swap: sym!(
                mpv_render_context_report_swap,
                FnRenderContextReportSwap
            ),
            mpv_render_context_free: sym!(mpv_render_context_free, FnRenderContextFree),
            _lib: lib,
        })
    }

    pub unsafe fn set_option(&self, ctx: *mut mpv_handle, key: &str, val: &str) -> c_int {
        let Ok(k) = CString::new(key) else { return -4 };
        let Ok(v) = CString::new(val) else { return -4 };
        (self.mpv_set_option_string)(ctx, k.as_ptr(), v.as_ptr())
    }

    pub unsafe fn set_property_str(&self, ctx: *mut mpv_handle, key: &str, val: &str) -> c_int {
        let Ok(k) = CString::new(key) else { return -4 };
        let Ok(v) = CString::new(val) else { return -4 };
        (self.mpv_set_property_string)(ctx, k.as_ptr(), v.as_ptr())
    }

    pub unsafe fn get_property_str(&self, ctx: *mut mpv_handle, key: &str) -> Option<String> {
        let k = CString::new(key).ok()?;
        let ptr = (self.mpv_get_property_string)(ctx, k.as_ptr());
        if ptr.is_null() {
            return None;
        }
        let s = CStr::from_ptr(ptr).to_string_lossy().into_owned();
        (self.mpv_free)(ptr as *mut c_void);
        Some(s)
    }

    pub unsafe fn get_property_f64(&self, ctx: *mut mpv_handle, key: &str) -> Option<f64> {
        let k = CString::new(key).ok()?;
        let mut out: c_double = 0.0;
        let rc = (self.mpv_get_property)(
            ctx,
            k.as_ptr(),
            MPV_FORMAT_DOUBLE,
            (&mut out as *mut c_double) as *mut c_void,
        );
        if rc >= 0 && out.is_finite() {
            Some(out)
        } else {
            None
        }
    }

    pub unsafe fn get_property_i64(&self, ctx: *mut mpv_handle, key: &str) -> Option<i64> {
        let k = CString::new(key).ok()?;
        let mut out: i64 = 0;
        let rc = (self.mpv_get_property)(
            ctx,
            k.as_ptr(),
            MPV_FORMAT_INT64,
            (&mut out as *mut i64) as *mut c_void,
        );
        if rc >= 0 {
            Some(out)
        } else {
            None
        }
    }

    pub unsafe fn get_property_bool(&self, ctx: *mut mpv_handle, key: &str) -> Option<bool> {
        let k = CString::new(key).ok()?;
        let mut out: c_int = 0;
        let rc = (self.mpv_get_property)(
            ctx,
            k.as_ptr(),
            MPV_FORMAT_FLAG,
            (&mut out as *mut c_int) as *mut c_void,
        );
        if rc >= 0 {
            Some(out != 0)
        } else {
            None
        }
    }

    pub unsafe fn command(&self, ctx: *mut mpv_handle, args: &[&str]) -> c_int {
        let mut cstrings = Vec::with_capacity(args.len());
        for a in args {
            let Ok(cs) = CString::new(*a) else { return -4 };
            cstrings.push(cs);
        }
        let mut ptrs: Vec<*const c_char> = cstrings.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        (self.mpv_command)(ctx, ptrs.as_ptr())
    }
}
