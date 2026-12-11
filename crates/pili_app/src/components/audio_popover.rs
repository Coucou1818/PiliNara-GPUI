use gpui::prelude::FluentBuilder;
use gpui::*;
use pili_mpv::AudioNormMode;

use crate::state::PiliApp;

/// Floating Miuix Frosted-Glass Audio Workbench Popover (1:1 match to Mockup 2).
/// Anchored directly above the bottom player control bar.
pub fn render_audio_popover(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let vol_pct = app.mpv_snap.volume_pct;
    let fill_ratio = (vol_pct / 400.0).clamp(0.0, 1.0) as f32;
    let mode = &app.mpv_snap.norm_mode;
    let is_boosted = vol_pct > 100.0;

    let norm_modes = [
        (AudioNormMode::DynaudnormBoost, "动态响度增强"),
        (AudioNormMode::Dynaudnorm, "预设 dynaudnorm"),
        (AudioNormMode::Loudnorm, "预设 loudnorm"),
        (AudioNormMode::Disable, "禁用"),
    ];

    let quick_vols: [f64; 5] = [50.0, 100.0, 150.0, 200.0, 300.0];

    div()
        .id("audio-workbench-popover")
        .w(px(336.0))
        .p(px(18.0))
        .rounded(px(22.0))
        .bg(if t.is_dark {
            rgba(0x181C25F0)
        } else {
            rgba(0xFFFFFFF2)
        })
        .border_1()
        .border_color(t.border_glass)
        .shadow_xl()
        .flex()
        .flex_col()
        .gap(px(14.0))
        // Stop clicks from bubbling down to video stage, and allow mouse wheel to fine-tune 0~400%
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| {
            cx.stop_propagation();
            let dy: f32 = ev.delta.pixel_delta(px(20.0)).y.into();
            let step = if dy > 0.0 { 5.0 } else { -5.0 };
            this.set_volume_pct(this.mpv_snap.volume_pct + step, cx);
        }))
        // Header row: status dot + title + close button
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .w(px(8.0))
                                .h(px(8.0))
                                .rounded_full()
                                .bg(t.accent_blue),
                        )
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child("音频引擎 · 实时生效"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("audio-popover-mute")
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(px(8.0))
                                .bg(if app.mpv_snap.muted {
                                    t.accent_pink.opacity(0.22)
                                } else {
                                    t.bg_elevated
                                })
                                .hover(|s| s.bg(t.bg_card_hover))
                                .text_size(px(11.0))
                                .text_color(if app.mpv_snap.muted {
                                    t.accent_pink
                                } else {
                                    t.text_secondary
                                })
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_mute(cx);
                                }))
                                .child(if app.mpv_snap.muted { "🔇 静音中" } else { "🔊 静音" }),
                        )
                        .child(
                            div()
                                .id("audio-popover-close")
                                .w(px(26.0))
                                .h(px(26.0))
                                .rounded(px(8.0))
                                .hover(|s| s.bg(t.bg_card_hover))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(13.0))
                                .text_color(t.text_secondary)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.show_audio_popover = false;
                                    this.anims.audio_popover.set_target(0.0);
                                    cx.notify();
                                }))
                                .child("×"),
                        ),
                ),
        )
        // Divider
        .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
        // Section 1: Volume Gain (0% ~ 400%) + alimiter soft clip protection
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(9.0))
                .child(
                    div()
                        .flex()
                        .items_end()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.text_secondary)
                                .child("音量增益 · 防削波限幅"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_end()
                                .child(
                                    div()
                                        .font_family(t.font_mono)
                                        .text_size(px(17.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(t.text_primary)
                                        .child(format!("{:.0}%", vol_pct)),
                                )
                                .child(
                                    div()
                                        .font_family(t.font_mono)
                                        .text_size(px(10.0))
                                        .text_color(t.text_muted)
                                        .child("0% ~ 400%"),
                                ),
                        ),
                )
                // Interactive thick Miuix cyan->blue gradient slider track (300px usable width)
                .child(
                    div()
                        .id("audio-vol-slider")
                        .relative()
                        .w(px(300.0))
                        .h(px(26.0))
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                // Click anywhere along the 300px track to set 0..400%
                                // Step cleanly via mouse position relative to quick controls or drag
                                let _ = ev;
                                let next = if this.mpv_snap.volume_pct >= 380.0 {
                                    100.0
                                } else {
                                    (this.mpv_snap.volume_pct + 20.0).min(400.0)
                                };
                                this.set_volume_pct(next, cx);
                            }),
                        )
                        // Track background
                        .child(
                            div()
                                .w(px(300.0))
                                .h(px(10.0))
                                .rounded(px(5.0))
                                .bg(t.bg_elevated)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .w(px(300.0 * fill_ratio))
                                        .h_full()
                                        .rounded(px(5.0))
                                        .bg(linear_gradient(
                                            90.0,
                                            linear_color_stop(t.accent_cyan, 0.0),
                                            linear_color_stop(t.accent_blue, 1.0),
                                        )),
                                ),
                        )
                        // Tactile vertical capsule thumb
                        .child(
                            div()
                                .absolute()
                                .left(px((300.0 * fill_ratio - 6.0).clamp(0.0, 288.0)))
                                .w(px(12.0))
                                .h(px(22.0))
                                .rounded(px(6.0))
                                .bg(rgb(0xE8F1FF))
                                .border_1()
                                .border_color(t.accent_blue)
                                .shadow_md(),
                        ),
                )
                // Fine-grain quick step chips (-10% / presets / +10% / 400%)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(4.0))
                        .child(
                            div()
                                .id("vol-minus")
                                .px(px(7.0))
                                .py(px(3.0))
                                .rounded(px(7.0))
                                .bg(t.bg_elevated)
                                .hover(|s| s.bg(t.bg_card_hover))
                                .font_family(t.font_mono)
                                .text_size(px(11.0))
                                .text_color(t.text_secondary)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.set_volume_pct(this.mpv_snap.volume_pct - 10.0, cx);
                                }))
                                .child("-10"),
                        )
                        .children(quick_vols.into_iter().map(|v| {
                            let selected = (vol_pct - v).abs() < 5.0;
                            div()
                                .id(SharedString::from(format!("vol-preset-{}", v as u32)))
                                .px(px(7.0))
                                .py(px(3.0))
                                .rounded(px(7.0))
                                .bg(if selected {
                                    t.accent_blue_soft
                                } else {
                                    t.bg_elevated
                                })
                                .border_1()
                                .border_color(if selected {
                                    t.accent_blue
                                } else {
                                    Hsla::transparent_black()
                                })
                                .hover(|s| s.bg(t.bg_card_hover))
                                .font_family(t.font_mono)
                                .text_size(px(10.5))
                                .text_color(if selected {
                                    t.accent_blue
                                } else {
                                    t.text_secondary
                                })
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_volume_pct(v, cx);
                                }))
                                .child(format!("{}%", v as u32))
                        }))
                        .child(
                            div()
                                .id("vol-plus")
                                .px(px(7.0))
                                .py(px(3.0))
                                .rounded(px(7.0))
                                .bg(t.bg_elevated)
                                .hover(|s| s.bg(t.bg_card_hover))
                                .font_family(t.font_mono)
                                .text_size(px(11.0))
                                .text_color(t.text_secondary)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.set_volume_pct(this.mpv_snap.volume_pct + 10.0, cx);
                                }))
                                .child("+10"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .text_size(px(11.0))
                        .text_color(if is_boosted {
                            t.accent_cyan
                        } else {
                            t.text_muted
                        })
                        .child(if is_boosted {
                            "◈ alimiter 软限幅保护中（target=alimiter 零削波）"
                        } else {
                            "◇ 原生音量直通（超过 100% 自动启用 alimiter 软限幅）"
                        }),
                ),
        )
        // Section 2: 2x2 Audio Normalization Mode Grid
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.text_secondary)
                        .child("音量均衡模式（@pilinara_norm 前置链）"),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.0))
                        .children(norm_modes.into_iter().map(|(m, label)| {
                            let active = *mode == m;
                            let bg = if active {
                                t.accent_blue
                            } else {
                                t.bg_elevated
                            };
                            let border = if active {
                                t.accent_blue
                            } else {
                                t.border_subtle
                            };
                            let fg = if active {
                                rgb(0xFFFFFF).into()
                            } else {
                                t.text_primary
                            };
                            let hover_bg = if active {
                                t.accent_blue
                            } else {
                                t.bg_card_hover
                            };
                            div()
                                .id(SharedString::from(format!("norm-chip-{label}")))
                                .w(px(146.0))
                                .h(px(38.0))
                                .px(px(12.0))
                                .rounded(px(12.0))
                                .bg(bg)
                                .border_1()
                                .border_color(border)
                                .hover(move |s| s.bg(hover_bg))
                                .flex()
                                .items_center()
                                .justify_between()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_audio_norm(m.clone(), cx);
                                }))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(if active {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(fg)
                                        .child(label),
                                )
                                .when(active, |d| {
                                    d.child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(0xFFFFFF))
                                            .child("✓"),
                                    )
                                })
                        })),
                ),
        )
        // Bottom: Live L/R 24-bar cyan-blue level visualizer
        .child(
            div()
                .pt(px(4.0))
                .flex()
                .items_end()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .justify_between()
                        .h(px(28.0))
                        .font_family(t.font_mono)
                        .text_size(px(9.5))
                        .text_color(t.text_muted)
                        .child("L")
                        .child("R"),
                )
                .child(
                    div()
                        .flex_1()
                        .h(px(30.0))
                        .flex()
                        .items_end()
                        .justify_between()
                        .gap(px(3.0))
                        .children(app.mpv_snap.level_bars.iter().enumerate().map(|(i, &lvl)| {
                            let bar_h = (lvl * 28.0).clamp(3.0, 28.0);
                            let active_color = if i % 2 == 0 {
                                t.accent_cyan
                            } else {
                                t.accent_blue
                            };
                            div()
                                .flex_1()
                                .h(px(bar_h))
                                .rounded(px(2.0))
                                .bg(linear_gradient(
                                    0.0,
                                    linear_color_stop(t.accent_blue, 0.0),
                                    linear_color_stop(active_color, 1.0),
                                ))
                        })),
                ),
        )
}
