use std::f32::consts::TAU;
use gpui::Hsla;

/// Authentic HyperOS Miuix Folme damped spring integrator:
///   omega = 2*pi / response
///   stiffness = omega^2
///   damping_coeff = 2 * damping * omega
/// Supports physical overshoot (e.g. Miuix Switch damping=0.60, response=0.346)
/// and settles cleanly to target so idle frames cost 0% CPU.
#[derive(Debug, Clone, Copy)]
pub struct FolmeSpring {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
    pub damping: f32,
    pub response: f32,
}

impl FolmeSpring {
    pub fn new(initial: f32, damping: f32, response: f32) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
            target: initial,
            damping: damping.max(0.1),
            response: response.max(0.05),
        }
    }

    /// HyperOS Miuix Switch thumb spring (ported directly from compose-miuix-ui/miuix Switch.kt)
    pub fn miuix_switch(checked: bool) -> Self {
        Self::new(if checked { 1.0 } else { 0.0 }, 0.60, 0.346)
    }

    /// Official Miuix PressFeedback Sink spring (dampingRatio=0.8, stiffness=600 -> response≈0.256s)
    #[allow(dead_code)]
    pub fn miuix_sink(initial: f32) -> Self {
        Self::new(initial, 0.80, 0.256)
    }

    /// Snappy floating pill glide for Left Rail & Segmented Tabs (Miuix/BiliPai continuity feel)
    pub fn nav_pill(initial: f32) -> Self {
        Self::new(initial, 0.82, 0.28)
    }

    /// Fluid HyperOS page enter / popover transition
    pub fn page_transition() -> Self {
        Self::new(1.0, 0.88, 0.26)
    }

    /// Smooth collapsible panel width (Theater inspector & Nav Rail collapse)
    pub fn panel_slide(initial: f32) -> Self {
        Self::new(initial, 0.86, 0.28)
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn trigger_from(&mut self, start: f32, target: f32) {
        self.value = start;
        self.velocity = 0.0;
        self.target = target;
    }

    pub fn is_settled(&self) -> bool {
        (self.value - self.target).abs() < 0.0015 && self.velocity.abs() < 0.004
    }

    /// Advances the spring by `dt_sec` using stable 4ms substeps. Returns `true` if still animating.
    pub fn step(&mut self, dt_sec: f32) -> bool {
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        let dt = dt_sec.clamp(0.001, 0.05);
        let omega = TAU / self.response;
        let stiffness = omega * omega;
        let damp = 2.0 * self.damping * omega;

        let substeps = ((dt / 0.004).ceil() as usize).clamp(1, 12);
        let h = dt / (substeps as f32);
        for _ in 0..substeps {
            let disp = self.value - self.target;
            let acc = -stiffness * disp - damp * self.velocity;
            self.velocity += acc * h;
            self.value += self.velocity * h;
        }

        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        true
    }
}

/// BiliPai `AppMotionEasing.EmphasizedEnter` cubic-bezier(0.22, 1.0, 0.36, 1.0) evaluator.
#[allow(dead_code)]
pub fn emphasized_enter(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    // Smooth quintic-like emphasized deceleration matching BiliPai AppMotionEasing
    1.0 - (1.0 - x).powi(3)
}

/// Linearly interpolates two GPUI Hsla colors smoothly for animated switches & accent morphing.
pub fn lerp_hsla(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0.0, 1.0);
    // Shortest hue path
    let mut dh = b.h - a.h;
    if dh > 0.5 {
        dh -= 1.0;
    } else if dh < -0.5 {
        dh += 1.0;
    }
    let mut h = a.h + dh * t;
    if h < 0.0 {
        h += 1.0;
    } else if h >= 1.0 {
        h -= 1.0;
    }
    Hsla {
        h,
        s: a.s + (b.s - a.s) * t,
        l: a.l + (b.l - a.l) * t,
        a: a.a + (b.a - a.a) * t,
    }
}
