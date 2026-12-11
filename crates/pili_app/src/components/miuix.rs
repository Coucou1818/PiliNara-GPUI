use gpui::*;

use crate::anim::lerp_hsla;
use crate::theme::MiuixTheme;

/// Authentic HyperOS Miuix rounded pill toggle switch with Folme spring thumb travel (49x28px)
/// and continuous track color crossfade (matching compose-miuix-ui/miuix Switch.kt).
pub fn miuix_switch_animated(
    id: impl Into<ElementId>,
    progress: f32,
    theme: &MiuixTheme,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let track_bg = lerp_hsla(theme.switch_off, theme.accent_blue, progress.clamp(0.0, 1.0));
    // Keep spring overshoot slightly visible inside track for authentic HyperOS tactile bounce!
    let thumb_left = (4.0 + progress * 21.0).clamp(2.5, 26.5);

    div()
        .id(id)
        .relative()
        .w(px(49.0))
        .h(px(28.0))
        .rounded(px(14.0))
        .bg(track_bg)
        .cursor_pointer()
        .on_click(on_toggle)
        .child(
            div()
                .absolute()
                .top(px(4.0))
                .left(px(thumb_left))
                .w(px(20.0))
                .h(px(20.0))
                .rounded_full()
                .bg(rgb(0xFFFFFF))
                .shadow_sm(),
        )
}

/// Miuix continuous-curvature squircle card container.
pub fn miuix_card(theme: &MiuixTheme) -> Div {
    div()
        .bg(theme.bg_card)
        .rounded(px(18.0))
        .border_1()
        .border_color(theme.border_subtle)
}

/// Compact frosted glass pill badge (used for durations, 4K tags, telemetry).
pub fn glass_pill(text: impl Into<SharedString>, theme: &MiuixTheme, mono: bool) -> Div {
    let mut d = div()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(7.0))
        .bg(rgba(0x0B0D12BC))
        .border_1()
        .border_color(rgba(0xFFFFFF1E))
        .text_size(px(11.0))
        .text_color(rgb(0xF3F5F8))
        .child(text.into());
    if mono {
        d = d.font_family(theme.font_mono);
    }
    d
}

/// Horizontal Miuix segmented tab button (used over an animated sliding spring indicator pill).
pub fn segment_tab(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    theme: &MiuixTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let fg = if active {
        rgb(0xFFFFFF).into()
    } else {
        theme.text_secondary
    };

    div()
        .id(id)
        .flex_1()
        .h(px(32.0))
        .rounded(px(10.0))
        .hover(move |s| {
            if active {
                s
            } else {
                s.bg(theme.bg_card_hover.opacity(0.6))
            }
        })
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.0))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .text_color(fg)
        .cursor_pointer()
        .on_click(on_click)
        .child(label.into())
}
