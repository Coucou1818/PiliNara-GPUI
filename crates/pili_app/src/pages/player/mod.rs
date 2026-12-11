mod inspector;

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::components::audio_popover::render_audio_popover;
use self::inspector::render_inspector;
use crate::state::{format_time, PiliApp};

/// Theater Video Player Cockpit (1:1 match to Mockup 3 + Mockup 2 Audio Workbench + Real Bilibili M2).
pub fn render_player_page(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let (pos_sec, dur_sec) = app.effective_pos_dur();
    let progress = if dur_sec > 0.1 {
        (pos_sec / dur_sec).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let playing = app.effective_playing();

    let stage_img = app
        .video_frame_img
        .clone()
        .or_else(|| {
            app.video_detail
                .as_ref()
                .and_then(|d| app.cover_cache.get(&d.cover_url).cloned())
        })
        .unwrap_or_else(|| app.stage_backdrop.clone());

    let hdr_suffix = if app.mpv_snap.hdr_mode != "SDR" {
        format!(" · {}", app.mpv_snap.hdr_mode)
    } else {
        String::new()
    };
    let hud_line1 = format!(
        "{} · {}p {:.0}fps{} · Rust {}T",
        app.mpv_snap.hwdec_current,
        app.mpv_snap.video_height.max(360),
        app.mpv_snap.fps.max(24.0),
        hdr_suffix,
        app.rust_core.concurrency,
    );
    let hud_line2 = format!(
        "{:.1} MB/s · {} · {:.0}%",
        app.rust_core.throughput_mbps,
        app.mpv_snap.norm_mode.short_tag(),
        app.mpv_snap.volume_pct,
    );

    let curve_data = app.density_curve.clone();
    let cyan_stroke = t.accent_cyan;
    let cyan_fill = t.accent_cyan.opacity(0.22);
    let active_quality = app.active_quality_label();

    // Silky 60fps+ lane-locked, Pakku-merged danmaku window in O(log N)
    let visible_danmaku: Vec<(f32, f32, u32, bool, SharedString)> =
        if app.show_danmaku && !app.scheduled_danmaku.is_empty() {
            let start_t = (pos_sec - 9.2).max(0.0);
            let start_idx = app
                .scheduled_danmaku
                .partition_point(|d| d.time_sec < start_t);
            let end_idx = app
                .scheduled_danmaku
                .partition_point(|d| d.time_sec <= pos_sec + 0.05);
            app.scheduled_danmaku[start_idx..end_idx]
                .iter()
                .filter_map(|dm| {
                    let elapsed = pos_sec - dm.time_sec;
                    if elapsed < 0.0 || elapsed > dm.duration_sec {
                        return None;
                    }
                    if dm.mode == 5 || dm.mode == 4 {
                        let top = if dm.mode == 5 {
                            20.0 + (dm.lane as f32) * 32.0
                        } else {
                            340.0 - (dm.lane as f32) * 32.0
                        };
                        Some((top, 0.36, dm.color_rgb, dm.merged_count > 1, dm.text.clone()))
                    } else {
                        let ratio = (elapsed / dm.duration_sec) as f32;
                        let left_rel = 1.0 - ratio * 1.36;
                        let top = 20.0 + (dm.lane as f32) * 33.0;
                        Some((
                            top,
                            left_rel,
                            dm.color_rgb,
                            dm.merged_count > 1,
                            dm.text.clone(),
                        ))
                    }
                })
                .take(28)
                .collect()
        } else {
            Vec::new()
        };

    let inspector_w = app.anims.inspector_width.value.clamp(0.0, 356.0);

    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .px(px(16.0))
        .pb(px(14.0))
        .pt(px(4.0))
        .flex()
        .gap(if inspector_w > 4.0 { px(14.0) } else { px(0.0) })
        // ====================================================================
        // LEFT MAIN THEATER STAGE (min_w_0 + absolute img = NEVER clips right sidebar!)
        // ====================================================================
        .child(
            div()
                .id("player-stage")
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .rounded(px(20.0))
                .overflow_hidden()
                .bg(rgb(0x05070B))
                .border_1()
                .border_color(t.border_subtle)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if this.show_audio_popover || this.show_quality_menu {
                            this.show_audio_popover = false;
                            this.show_quality_menu = false;
                            this.anims.audio_popover.set_target(0.0);
                            this.anims.quality_popover.set_target(0.0);
                            cx.notify();
                        }
                    }),
                )
                .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| {
                    let dy: f32 = ev.delta.pixel_delta(px(20.0)).y.into();
                    let step = if dy > 0.0 { 5.0 } else { -5.0 };
                    this.set_volume_pct(this.mpv_snap.volume_pct + step, cx);
                }))
                // Real libmpv video frame OR cover backdrop (absolute inset_0 so intrinsic 4K width never pushes flexbox!)
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .child(img(stage_img).w_full().h_full().object_fit(ObjectFit::Contain)),
                )
                // Silky 60fps Collision-Free Bilibili Danmaku Overlay (non-wrapping, zero heavy boxes!)
                .when(app.show_danmaku && !visible_danmaku.is_empty(), |d| {
                    d.children(visible_danmaku.into_iter().map(
                        |(top, left_rel, color_rgb, is_merged, text)| {
                            let col = if color_rgb == 0 { 0xFFFFFF } else { color_rgb };
                            div()
                                .absolute()
                                .top(px(top))
                                .left(relative(left_rel))
                                .whitespace_nowrap()
                                .px(px(5.0))
                                .rounded(px(6.0))
                                .when(is_merged, |el| {
                                    el.bg(rgba(0x00000058))
                                        .border_1()
                                        .border_color(t.accent_cyan.opacity(0.45))
                                })
                                .text_size(px(if is_merged { 17.5 } else { 16.0 }))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(col))
                                .child(text)
                        },
                    ))
                })
                // Top-left status / loading / open-local pill
                .when(app.player_loading || !app.mpv_snap.has_media, |d| {
                    let label = if app.player_loading {
                        app.player_status.clone()
                    } else {
                        "▶ 点击载入本地视频，或按 Ctrl+K 搜索 B 站视频".into()
                    };
                    d.child(
                        div()
                            .id("stage-open-file-hint")
                            .absolute()
                            .top(px(14.0))
                            .left(px(16.0))
                            .px(px(12.0))
                            .py(px(7.0))
                            .rounded(px(12.0))
                            .bg(rgba(0x10141DD4))
                            .border_1()
                            .border_color(rgba(0xFFFFFF24))
                            .hover(|s| s.bg(rgba(0x2B7FFFE0)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .text_size(px(12.0))
                            .text_color(rgb(0xF3F5F8))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.player_loading {
                                    this.open_local_file_dialog(cx);
                                }
                            }))
                            .child(label),
                    )
                })
                // Top-right Hermes-style Monospace Telemetry HUD Pill
                .when(app.show_hud_pill, |d| {
                    d.child(
                        div()
                            .id("stage-hud-pill")
                            .absolute()
                            .top(px(14.0))
                            .right(px(16.0))
                            .px(px(12.0))
                            .py(px(7.0))
                            .rounded(px(12.0))
                            .bg(rgba(0x10141DC8))
                            .border_1()
                            .border_color(rgba(0xFFFFFF1F))
                            .flex()
                            .flex_col()
                            .items_end()
                            .gap(px(2.0))
                            .font_family(t.font_mono)
                            .text_size(px(11.0))
                            .text_color(rgba(0xE8EEF8E6))
                            .child(hud_line1)
                            .child(div().text_color(t.accent_cyan).child(hud_line2)),
                    )
                })
                // Floating Quality / Codec Selector Popover with Folme spring entrance
                .when(app.show_quality_menu, |d| {
                    let qp = app.anims.quality_popover.value.clamp(0.0, 1.08);
                    let bottom_px = 78.0 + qp * 16.0;
                    d.child(
                        div()
                            .absolute()
                            .right(px(220.0))
                            .bottom(px(bottom_px))
                            .opacity(qp.clamp(0.0, 1.0))
                            .child(render_quality_popover(app, cx)),
                    )
                })
                // Floating Audio Workbench Popover (Mockup 2) with Folme spring entrance
                .when(app.show_audio_popover, |d| {
                    let ap = app.anims.audio_popover.value.clamp(0.0, 1.08);
                    let bottom_px = 78.0 + ap * 16.0;
                    d.child(
                        div()
                            .absolute()
                            .right(px(46.0))
                            .bottom(px(bottom_px))
                            .opacity(ap.clamp(0.0, 1.0))
                            .child(render_audio_popover(app, cx)),
                    )
                })
                // ============================================================
                // BOTTOM FLOATING MIUIX GLASS CONTROL BAR + REAL DANMAKU CURVE
                // ============================================================
                .child(
                    div()
                        .absolute()
                        .left(px(18.0))
                        .right(px(18.0))
                        .bottom(px(14.0))
                        .flex()
                        .flex_col()
                        .gap(px(0.0))
                        // Glowing cyan-blue Rust danmaku density curve directly above bar
                        .child(
                            div()
                                .w_full()
                                .h(px(34.0))
                                .px(px(16.0))
                                .child(
                                    canvas(
                                        move |_, _, _| {},
                                        move |bounds, _, window, _| {
                                            paint_density_curve(
                                                bounds,
                                                &curve_data,
                                                cyan_stroke,
                                                cyan_fill,
                                                window,
                                            );
                                        },
                                    )
                                    .size_full(),
                                ),
                        )
                        // Floating frosted glass pill control bar
                        .child(
                            div()
                                .w_full()
                                .px(px(16.0))
                                .py(px(11.0))
                                .rounded(px(18.0))
                                .bg(rgba(0x141822D9))
                                .border_1()
                                .border_color(rgba(0xFFFFFF24))
                                .shadow_lg()
                                .flex()
                                .flex_col()
                                .gap(px(9.0))
                                // Interactive Progress Bar
                                .child(
                                    div()
                                        .id("player-seek-bar")
                                        .relative()
                                        .w_full()
                                        .h(px(14.0))
                                        .flex()
                                        .items_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                                                cx.stop_propagation();
                                                let win_w: f32 =
                                                    window.viewport_size().width.into();
                                                let stage_w = if this.theater_mode {
                                                    (win_w - 140.0).max(300.0)
                                                } else {
                                                    (win_w - 510.0).max(300.0)
                                                };
                                                let x: f32 = ev.position.x.into();
                                                let ratio = ((x - 118.0) / stage_w).clamp(0.0, 1.0);
                                                this.seek_ratio(ratio as f64, cx);
                                            }),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .h(px(5.0))
                                                .rounded(px(3.0))
                                                .bg(rgba(0xFFFFFF26))
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .w(relative(progress))
                                                        .h_full()
                                                        .rounded(px(3.0))
                                                        .bg(linear_gradient(
                                                            90.0,
                                                            linear_color_stop(t.accent_blue, 0.0),
                                                            linear_color_stop(t.accent_cyan, 1.0),
                                                        )),
                                                ),
                                        ),
                                )
                                // Bottom control buttons row
                                .child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        // Left controls: play/pause, next ep, timestamp
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(12.0))
                                                .child(
                                                    div()
                                                        .id("btn-play-pause")
                                                        .w(px(30.0))
                                                        .h(px(30.0))
                                                        .rounded(px(9.0))
                                                        .hover(|s| s.bg(rgba(0xFFFFFF18)))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .text_size(px(14.0))
                                                        .text_color(rgb(0xFFFFFF))
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.toggle_play_pause(cx);
                                                        }))
                                                        .child(if playing { "❚❚" } else { "▶" }),
                                                )
                                                .child(
                                                    div()
                                                        .id("btn-next-ep")
                                                        .w(px(28.0))
                                                        .h(px(28.0))
                                                        .rounded(px(8.0))
                                                        .hover(|s| s.bg(rgba(0xFFFFFF18)))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .text_size(px(13.0))
                                                        .text_color(rgba(0xFFFFFFCC))
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            if !this.episodes.is_empty() {
                                                                let next = (this.current_episode + 1)
                                                                    % this.episodes.len();
                                                                this.switch_episode(next, cx);
                                                            }
                                                        }))
                                                        .child("⏭"),
                                                )
                                                .child(
                                                    div()
                                                        .font_family(t.font_mono)
                                                        .text_size(px(12.0))
                                                        .text_color(rgba(0xFFFFFFDD))
                                                        .child(format!(
                                                            "{} / {}",
                                                            format_time(pos_sec),
                                                            format_time(dur_sec)
                                                        )),
                                                ),
                                        )
                                        // Right controls: Quality Switcher, Speed, Audio Workbench, Danmaku, Theater, Fullscreen
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .id("btn-quality")
                                                        .px(px(10.0))
                                                        .py(px(4.0))
                                                        .rounded(px(8.0))
                                                        .bg(if app.show_quality_menu {
                                                            t.accent_blue
                                                        } else {
                                                            rgba(0xFFFFFF16).into()
                                                        })
                                                        .hover(|s| s.bg(t.accent_blue))
                                                        .font_family(t.font_mono)
                                                        .text_size(px(11.0))
                                                        .text_color(rgb(0xFFFFFF))
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.toggle_quality_menu(cx);
                                                        }))
                                                        .child(active_quality),
                                                )
                                                .child(
                                                    div()
                                                        .id("btn-speed")
                                                        .px(px(9.0))
                                                        .py(px(4.0))
                                                        .rounded(px(8.0))
                                                        .bg(rgba(0xFFFFFF16))
                                                        .hover(|s| s.bg(rgba(0xFFFFFF28)))
                                                        .font_family(t.font_mono)
                                                        .text_size(px(11.0))
                                                        .text_color(rgb(0xFFFFFF))
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.cycle_speed(cx);
                                                        }))
                                                        .child(format!(
                                                            "{:.2}x",
                                                            app.mpv_snap.speed
                                                        )),
                                                )
                                                // Volume & Audio Workbench Trigger
                                                .child(
                                                    div()
                                                        .id("btn-audio-workbench")
                                                        .px(px(10.0))
                                                        .py(px(4.0))
                                                        .rounded(px(9.0))
                                                        .bg(if app.show_audio_popover {
                                                            t.accent_blue
                                                        } else {
                                                            rgba(0xFFFFFF18).into()
                                                        })
                                                        .hover(|s| s.bg(t.accent_blue))
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(5.0))
                                                        .font_family(t.font_mono)
                                                        .text_size(px(11.5))
                                                        .text_color(rgb(0xFFFFFF))
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.toggle_audio_popover(cx);
                                                        }))
                                                        .child(format!(
                                                            "🔊 {:.0}% · EQ",
                                                            app.mpv_snap.volume_pct
                                                        )),
                                                )
                                                // Danmaku toggle
                                                .child(
                                                    div()
                                                        .id("btn-danmaku-toggle")
                                                        .px(px(9.0))
                                                        .py(px(4.0))
                                                        .rounded(px(8.0))
                                                        .bg(if app.show_danmaku {
                                                            t.accent_blue
                                                        } else {
                                                            rgba(0xFFFFFF16).into()
                                                        })
                                                        .text_size(px(11.5))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(rgb(0xFFFFFF))
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.show_danmaku = !this.show_danmaku;
                                                            cx.notify();
                                                        }))
                                                        .child("弹"),
                                                )
                                                // Theater toggle
                                                .child(
                                                    div()
                                                        .id("btn-theater")
                                                        .w(px(28.0))
                                                        .h(px(28.0))
                                                        .rounded(px(8.0))
                                                        .hover(|s| s.bg(rgba(0xFFFFFF1C)))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .text_size(px(13.0))
                                                        .text_color(rgb(0xFFFFFF))
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.toggle_theater_mode(cx);
                                                        }))
                                                        .child(if app.theater_mode {
                                                            "◧"
                                                        } else {
                                                            "▭"
                                                        }),
                                                )
                                                // Fullscreen toggle
                                                .child(
                                                    div()
                                                        .id("btn-fullscreen")
                                                        .w(px(28.0))
                                                        .h(px(28.0))
                                                        .rounded(px(8.0))
                                                        .hover(|s| s.bg(rgba(0xFFFFFF1C)))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .text_size(px(13.0))
                                                        .text_color(rgb(0xFFFFFF))
                                                        .cursor_pointer()
                                                        .on_click(|_, window, _| {
                                                            window.toggle_fullscreen();
                                                        })
                                                        .child("⛶"),
                                                ),
                                        ),
                                ),
                        ),
                ),
        )
        // ====================================================================
        // RIGHT INSPECTOR PANEL (356px, flex_shrink_0 + Folme Spring Theater Collapse!)
        // ====================================================================
        .when(inspector_w > 6.0, |d| {
            d.child(
                div()
                    .w(px(inspector_w))
                    .flex_shrink_0()
                    .h_full()
                    .overflow_hidden()
                    .opacity((inspector_w / 356.0).clamp(0.0, 1.0))
                    .child(render_inspector(app, cx)),
            )
        })
}

fn render_quality_popover(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let streams = app
        .play_data
        .as_ref()
        .map(|p| p.videos.clone())
        .unwrap_or_default();

    div()
        .id("quality-popover")
        .w(px(240.0))
        .p(px(10.0))
        .rounded(px(18.0))
        .bg(if t.is_dark {
            rgba(0x181C25F4)
        } else {
            rgba(0xFFFFFFF5)
        })
        .border_1()
        .border_color(t.border_glass)
        .shadow_xl()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .px(px(8.0))
                .py(px(4.0))
                .text_size(px(11.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_muted)
                .child("画质与编码切换（无缝续播）"),
        )
        .when(streams.is_empty(), |d| {
            d.child(
                div()
                    .px(px(8.0))
                    .py(px(8.0))
                    .text_size(px(12.0))
                    .text_color(t.text_secondary)
                    .child("暂无可选 DASH 流"),
            )
        })
        .children(streams.into_iter().enumerate().map(|(idx, s)| {
            let active = idx == app.selected_stream_idx;
            let mbps = (s.bandwidth as f64) / 1_000_000.0;
            div()
                .id(SharedString::from(format!("q-stream-{idx}")))
                .h(px(34.0))
                .px(px(10.0))
                .rounded(px(10.0))
                .bg(if active {
                    t.accent_blue
                } else {
                    Hsla::transparent_black()
                })
                .hover(|st| {
                    st.bg(if active {
                        t.accent_blue
                    } else {
                        t.bg_card_hover
                    })
                })
                .flex()
                .items_center()
                .justify_between()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.switch_quality(idx, cx);
                }))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if active {
                            rgb(0xFFFFFF).into()
                        } else {
                            t.text_primary
                        })
                        .child(s.label),
                )
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_size(px(10.5))
                        .text_color(if active {
                            rgba(0xFFFFFFCC).into()
                        } else {
                            t.text_muted
                        })
                        .child(format!("{mbps:.1}M")),
                )
        }))
}

/// Paints the glowing cyan-blue Rust danmaku high-energy density curve onto GPUI's GPU canvas.
fn paint_density_curve(
    bounds: Bounds<Pixels>,
    curve: &[f32],
    stroke_color: Hsla,
    fill_color: Hsla,
    window: &mut Window,
) {
    if curve.len() < 2 {
        return;
    }
    let x0: f32 = bounds.origin.x.into();
    let y0: f32 = bounds.origin.y.into();
    let w: f32 = bounds.size.width.into();
    let h: f32 = bounds.size.height.into();
    if w <= 2.0 || h <= 2.0 {
        return;
    }

    let n = curve.len();
    let mut pts: Vec<Point<Pixels>> = Vec::with_capacity(n);
    for (i, &v) in curve.iter().enumerate() {
        let t = i as f32 / (n - 1) as f32;
        let px_x = x0 + t * w;
        let clamped = v.clamp(0.05, 1.0);
        let px_y = y0 + h - clamped * (h - 4.0) - 2.0;
        pts.push(point(px(px_x), px(px_y)));
    }

    let mut fill = PathBuilder::fill();
    fill.move_to(point(px(x0), px(y0 + h)));
    fill.line_to(pts[0]);
    for i in 0..pts.len() - 1 {
        let mid = point(
            px((f32::from(pts[i].x) + f32::from(pts[i + 1].x)) * 0.5),
            px((f32::from(pts[i].y) + f32::from(pts[i + 1].y)) * 0.5),
        );
        fill.curve_to(mid, pts[i]);
    }
    fill.line_to(*pts.last().unwrap());
    fill.line_to(point(px(x0 + w), px(y0 + h)));
    fill.close();
    if let Ok(path) = fill.build() {
        window.paint_path(path, fill_color);
    }

    let mut stroke = PathBuilder::stroke(px(2.0));
    stroke.move_to(pts[0]);
    for i in 0..pts.len() - 1 {
        let mid = point(
            px((f32::from(pts[i].x) + f32::from(pts[i + 1].x)) * 0.5),
            px((f32::from(pts[i].y) + f32::from(pts[i + 1].y)) * 0.5),
        );
        stroke.curve_to(mid, pts[i]);
    }
    stroke.line_to(*pts.last().unwrap());
    if let Ok(path) = stroke.build() {
        window.paint_path(path, stroke_color);
    }
}
