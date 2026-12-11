use crate::ffi::{mpv_handle, MpvLib};

pub const NORM_FILTER_LABEL: &str = "pilinara_norm";
pub const BOOST_FILTER_LABEL: &str = "pilinara_volume_boost";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioNormMode {
    DynaudnormBoost,
    Dynaudnorm,
    Loudnorm,
    Disable,
    Custom(String),
}

impl AudioNormMode {
    pub fn title(&self) -> &'static str {
        match self {
            Self::DynaudnormBoost => "动态响度增强",
            Self::Dynaudnorm => "预设 dynaudnorm",
            Self::Loudnorm => "预设 loudnorm",
            Self::Disable => "禁用",
            Self::Custom(_) => "自定义参数",
        }
    }

    pub fn short_tag(&self) -> &'static str {
        match self {
            Self::DynaudnormBoost => "dynaudnorm+",
            Self::Dynaudnorm => "dynaudnorm",
            Self::Loudnorm => "loudnorm",
            Self::Disable => "直通",
            Self::Custom(_) => "custom-af",
        }
    }

    pub fn filter_graph(&self) -> String {
        match self {
            Self::DynaudnormBoost => "dynaudnorm=f=150:g=7:p=0.9:m=15:s=12".to_string(),
            Self::Dynaudnorm => "dynaudnorm=g=5:f=250:r=0.9:p=0.5".to_string(),
            Self::Loudnorm => "loudnorm=I=-16:LRA=11:TP=-1.5".to_string(),
            Self::Disable => String::new(),
            Self::Custom(s) => sanitize_graph(s),
        }
    }
}

fn sanitize_graph(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    if s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
    {
        s = s[1..s.len() - 1].trim().to_string();
    }
    if let Some(rest) = s.strip_prefix("[aid1]") {
        s = rest.trim().to_string();
    }
    if let Some(rest) = s.strip_suffix("[ao]") {
        s = rest.trim().to_string();
    }
    s
}

/// Manages the verified two-stage audio filter chain on libmpv:
///   decode -> @pilinara_norm (af pre) -> @pilinara_volume_boost (af add, alimiter) -> AO
pub struct AudioChainState {
    pub norm_mode: AudioNormMode,
    pub volume_pct: f64,
    pub loudnorm_override: Option<String>,
    boost_attached: bool,
}

impl Default for AudioChainState {
    fn default() -> Self {
        Self {
            norm_mode: AudioNormMode::DynaudnormBoost,
            volume_pct: 100.0,
            loudnorm_override: None,
            boost_attached: false,
        }
    }
}

impl AudioChainState {
    pub unsafe fn set_loudnorm_override(
        &mut self,
        lib: &MpvLib,
        ctx: *mut mpv_handle,
        override_graph: Option<String>,
    ) {
        self.loudnorm_override = override_graph.filter(|s| !s.trim().is_empty());
        if self.norm_mode == AudioNormMode::Loudnorm {
            let mode = self.norm_mode.clone();
            self.apply_norm(lib, ctx, mode);
        }
    }

    pub unsafe fn apply_norm(&mut self, lib: &MpvLib, ctx: *mut mpv_handle, mode: AudioNormMode) {
        self.norm_mode = mode;
        let remove_label = format!("@{NORM_FILTER_LABEL}");
        let _ = lib.command(ctx, &["af", "remove", &remove_label]);

        let graph = match &self.norm_mode {
            AudioNormMode::Loudnorm => self
                .loudnorm_override
                .clone()
                .unwrap_or_else(|| self.norm_mode.filter_graph()),
            _ => self.norm_mode.filter_graph(),
        };
        if !graph.is_empty() {
            let spec = format!("@{NORM_FILTER_LABEL}:lavfi=graph=%{}%{}", graph.len(), graph);
            let _ = lib.command(ctx, &["af", "pre", &spec]);
        }
    }

    pub unsafe fn apply_volume(&mut self, lib: &MpvLib, ctx: *mut mpv_handle, volume_pct: f64) {
        let pct = volume_pct.clamp(0.0, 400.0);
        self.volume_pct = pct;
        let mult = pct / 100.0;

        if mult <= 1.0 {
            if self.boost_attached {
                let rm = format!("@{BOOST_FILTER_LABEL}");
                let _ = lib.command(ctx, &["af", "remove", &rm]);
                self.boost_attached = false;
            }
            let _ = lib.set_property_str(ctx, "volume", &format!("{pct:.2}"));
            return;
        }

        // Cubic loudness curve matching mpv native volume, capped at FFmpeg alimiter max 64.0
        let gain = (mult * mult * mult).min(64.0);
        let gain_str = format!("{gain:.6}");

        if !self.boost_attached {
            let _ = lib.set_property_str(ctx, "volume", "100");
            let spec = format!(
                "@{BOOST_FILTER_LABEL}:lavfi=[alimiter=level_in={gain_str}:limit=1:level=0]"
            );
            let rc = lib.command(ctx, &["af", "add", &spec]);
            if rc >= 0 {
                self.boost_attached = true;
            } else {
                // Fallback to native volume (safe because volume-max=400 is configured)
                let _ = lib.set_property_str(ctx, "volume", &format!("{pct:.2}"));
            }
            return;
        }

        // Explicit target="alimiter" avoids libmpv -12 error on auto_aresample nodes!
        let rc = lib.command(
            ctx,
            &["af-command", BOOST_FILTER_LABEL, "level_in", &gain_str, "alimiter"],
        );
        if rc < 0 {
            // Player idle / transitioning between files: cleanly re-attach filter
            let rm = format!("@{BOOST_FILTER_LABEL}");
            let _ = lib.command(ctx, &["af", "remove", &rm]);
            let _ = lib.set_property_str(ctx, "volume", "100");
            let spec = format!(
                "@{BOOST_FILTER_LABEL}:lavfi=[alimiter=level_in={gain_str}:limit=1:level=0]"
            );
            let retry = lib.command(ctx, &["af", "add", &spec]);
            self.boost_attached = retry >= 0;
            if retry < 0 {
                let _ = lib.set_property_str(ctx, "volume", &format!("{pct:.2}"));
            }
        }
    }

    pub unsafe fn on_playback_restart(&mut self, lib: &MpvLib, ctx: *mut mpv_handle) {
        let pct = self.volume_pct;
        if pct > 100.0 {
            self.apply_volume(lib, ctx, pct);
        }
    }
}
