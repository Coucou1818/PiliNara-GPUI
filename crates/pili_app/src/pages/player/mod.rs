mod inspector;
mod notes_tab;

use gpui::prelude::FluentBuilder;
use gpui::*;

use self::inspector::render_inspector;
use crate::components::audio_popover::render_audio_popover;
use crate::state::{format_time, PiliApp};

/// Theater Video Player Cockpit (M4 Pro: Auto-Hide Controls, VideoShot Preview, SponsorBlock, WebMask, OSD & Mini-Player).
pub fn render_player_page(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let (pos_sec, dur_sec) = app.effective_pos_dur();
    let progress = if dur_sec > 0.1 {
        (pos_sec / dur_sec).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let playing = app.effective_playing();
    let ctrl_alpha = app.anims.controls_alpha.value.clamp(0.0, 1.0);
    let ctrl_offset = (1.0 - ctrl_alpha) * 26.0;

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
    let webmask_suffix = if app.enable_webmask && app.webmask_timeline.is_active() {
        " · WebMask"
    } else {
        ""
    };
    let hud_line1 = format!(
        "{} · {}p {:.0}fps{}{} · Rust {}T",
        app.mpv_snap.hwdec_current,
        app.mpv_snap.video_height.max(360),
        app.mpv_snap.fps.max(24.0),
        hdr_suffix,
        webmask_suffix,
        app.rust_core.concurrency,
    );
    let hud_line2 = format!(
        "{:.1} MB/s · {} · {}{:.0}%",
        app.rust_core.throughput_mbps,
        app.mpv_snap.norm_mode.short_tag(),
        if app.mpv_snap.muted { "静音 " } else { "" },
        app.mpv_snap.volume_pct,
    );

    let stage_title: SharedString = app
        .video_detail
        .as_ref()
        .map(|d| d.title.clone().into())
        .or_else(|| {
            if !app.mpv_snap.media_title.is_empty() {
                Some(app.mpv_snap.media_title.clone().into())
            } else {
                None
            }
        })
        .unwrap_or_else(|| "BiliPaw 4K 剧场".into());

    let curve_data = app.density_curve.clone();
    let cyan_stroke = t.accent_cyan;
    let cyan_fill = t.accent_cyan.opacity(0.22);
    let active_quality = app.active_quality_label();

    // Silky 60fps+ lane-locked, Pakku-merged & WebMask portrait-aware danmaku window in O(log N)
    let dm_font_px = (16.0 * app.danmaku_prefs.font_scale).clamp(11.0, 26.0);
    let dm_base_opacity = app.danmaku_prefs.opacity.clamp(0.2, 1.0);
    let dm_row_pitch = (dm_font_px * 1.95).clamp(24.0, 44.0);
    let active_mask_box = if app.enable_webmask {
        app.webmask_timeline.rect_at(pos_sec)
    } else {
        None
    };

    let visible_danmaku: Vec<(f32, f32, u32, bool, f32, SharedString)> =
        if app.show_danmaku && !app.scheduled_danmaku.is_empty() {
            let start_t = (pos_sec - 13.5).max(0.0);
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
                    let (top, left_rel) = if dm.mode == 5 || dm.mode == 4 {
                        let y = if dm.mode == 5 {
                            22.0 + (dm.lane as f32) * dm_row_pitch
                        } else {
                            360.0 - (dm.lane as f32) * dm_row_pitch
                        };
                        (y, 0.36)
                    } else {
                        let ratio = (elapsed / dm.duration_sec) as f32;
                        let x = 1.0 - ratio * 1.36;
                        let y = 22.0 + (dm.lane as f32) * dm_row_pitch;
                        (y, x)
                    };

                    // WebMask portrait anti-block: smoothly dim danmaku intersecting the human silhouette!
                    let mut alpha = dm_base_opacity;
                    if let Some([mx0, my0, mx1, my1]) = active_mask_box {
                        let ny = (top / 540.0).clamp(0.0, 1.0);
                        let nx_center = (left_rel + 0.12).clamp(0.0, 1.0);
                        if nx_center >= mx0 && nx_center <= mx1 && ny >= my0 && ny <= my1 {
                            alpha *= 0.15;
                        }
                    }

                    Some((
                        top,
                        left_rel,
                        dm.color_rgb,
                        dm.merged_count > 1,
                        alpha,
                        dm.text.clone(),
                    ))
                })
                .take(32)
                .collect()
        } else {
            Vec::new()
        };

    let is_vfull = app.video_fullscreen;
    let inspector_w = if app.mini_player_mode || is_vfull {
        0.0
    } else {
        app.anims.inspector_width.value.clamp(0.0, 356.0)
    };

    // SponsorBlock colored progress bar markers
    let sponsor_bars: Vec<(f32, f32, u32)> = if app.enable_sponsorblock && dur_sec > 1.0 {
        app.sponsor_segments
            .iter()
            .map(|s| {
                let l = (s.start_sec / dur_sec).clamp(0.0, 1.0) as f32;
                let w = ((s.end_sec - s.start_sec) / dur_sec).clamp(0.008, 1.0 - l as f64) as f32;
                (l, w, s.color_hex())
            })
            .collect()
    } else {
        Vec::new()
    };

    // Hover VideoShot thumbnail + timestamp preview
    let hover_preview = app.seek_hover_ratio.map(|r| {
        let hover_sec = (r as f64) * dur_sec.max(1.0);
        let sb_tag = app
            .sponsor_segments
            .iter()
            .find(|s| hover_sec >= s.start_sec && hover_sec <= s.end_sec)
            .map(|s| s.category_cn());
        let thumb = app.videoshot_preview_img.as_ref().map(|(_, img)| img.clone());
        (r, format_time(hover_sec), sb_tag, thumb)
    });

    let seek_bounds = app.seek_bar_bounds.clone();

    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .px(if is_vfull {
            px(0.0)
        } else if app.mini_player_mode {
            px(8.0)
        } else {
            px(16.0)
        })
        .pb(if is_vfull {
            px(0.0)
        } else if app.mini_player_mode {
            px(8.0)
        } else {
            px(14.0)
        })
        .pt(if is_vfull { px(0.0) } else { px(4.0) })
        .flex()
        .gap(if inspector_w > 4.0 && !is_vfull {
            px(14.0)
        } else {
            px(0.0)
        })
        // ====================================================================
        // LEFT MAIN THEATER STAGE
        // ====================================================================
        .child(
            div()
                .id("player-stage")
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .rounded(if is_vfull { px(0.0) } else { px(16.0) })
                .overflow_hidden()
                .bg(rgb(0x000000))
                .when(!is_vfull, |d| d.border_1().border_color(t.border_subtle))
                .on_mouse_move(cx.listener(|this, _, _, cx| {
                    this.notify_player_mouse_move(cx);
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                        this.notify_player_mouse_move(cx);
                        if this.show_audio_popover || this.show_quality_menu {
                            this.show_audio_popover = false;
                            this.show_quality_menu = false;
                            this.anims.audio_popover.set_target(0.0);
                            this.anims.quality_popover.set_target(0.0);
                            cx.notify();
                            return;
                        }
                        if ev.click_count >= 2 {
                            this.toggle_video_fullscreen(window, cx);
                        }
                    }),
                )
                .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| {
                    let dy: f32 = ev.delta.pixel_delta(px(20.0)).y.into();
                    let step = if dy > 0.0 { 5.0 } else { -5.0 };
                    let next = (this.mpv_snap.volume_pct + step).clamp(0.0, 400.0);
                    this.set_volume_pct(next, cx);
                    this.show_osd(format!("🔊 音量 {:.0}%", next), Some((next / 400.0) as f32), cx);
                }))
                // Real libmpv video frame OR cover backdrop (+ optional zero-copy GPU child HWND sync)
                .child({
                    let gpu_hwnd_on = app.enable_gpu_hwnd
                        && !app.show_command_palette
                        && !app.show_audio_popover
                        && !app.show_quality_menu
                        && !app.show_login_modal
                        && app.context_menu.is_none()
                        && app.ocr_result_text.is_none()
                        && app.active_bangumi_modal.is_none()
                        && app.lightbox_url.is_none();
                    div()
                        .absolute()
                        .inset_0()
                        .child(canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                if gpu_hwnd_on {
                                    let scale = window.scale_factor();
                                    let x: f32 = bounds.origin.x.into();
                                    let y: f32 = bounds.origin.y.into();
                                    let w: f32 = bounds.size.width.into();
                                    let h: f32 = bounds.size.height.into();
                                    // Reserve bottom 68px strip only when floating controls are visible
                                    let bottom_reserve = if is_vfull && ctrl_alpha <= 0.03 {
                                        0
                                    } else {
                                        (68.0 * scale) as i32
                                    };
                                    crate::win_native::sync_video_child_hwnd(
                                        true,
                                        (x * scale) as i32,
                                        (y * scale) as i32,
                                        (w * scale) as i32,
                                        ((h * scale) as i32 - bottom_reserve).max(80),
                                    );
                                } else {
                                    crate::win_native::sync_video_child_hwnd(false, 0, 0, 0, 0);
                                }
                            },
                        ))
                        .child(img(stage_img).w_full().h_full().object_fit(ObjectFit::Contain))
                })
                // Silky 60fps Collision-Free & WebMask-Aware Bilibili Danmaku Overlay
                .when(app.show_danmaku && !visible_danmaku.is_empty(), |d| {
                    d.children(visible_danmaku.into_iter().map(
                        |(top, left_rel, color_rgb, is_merged, alpha, text)| {
                            let col = if color_rgb == 0 { 0xFFFFFF } else { color_rgb };
                            div()
                                .absolute()
                                .top(px(top))
                                .left(relative(left_rel))
                                .whitespace_nowrap()
                                .opacity(alpha)
                                .px(px(5.0))
                                .rounded(px(6.0))
                                .when(is_merged, |el| {
                                    el.bg(rgba(0x00000058))
                                        .border_1()
                                        .border_color(t.accent_cyan.opacity(0.45))
                                })
                                .text_size(px(if is_merged {
                                    dm_font_px + 1.5
                                } else {
                                    dm_font_px
                                }))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(col))
                                .child(text)
                        },
                    ))
                })
                // Auto-Hide Top Floating Title & Mini-Player Restore Pill
                .when(ctrl_alpha > 0.03, |d| {
                    d.child(
                        div()
                            .absolute()
                            .top(px(14.0 - ctrl_offset * 0.5))
                            .left(px(16.0))
                            .max_w(px(520.0))
                            .opacity(ctrl_alpha)
                            .px(px(12.0))
                            .py(px(7.0))
                            .rounded(px(12.0))
                            .bg(rgba(0x10141DD4))
                            .border_1()
                            .border_color(rgba(0xFFFFFF24))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(
                                div()
                                    .id("stage-back-btn")
                                    .px(px(7.0))
                                    .py(px(2.0))
                                    .rounded(px(7.0))
                                    .hover(|s| s.bg(rgba(0xFFFFFF22)))
                                    .text_size(px(12.0))
                                    .text_color(rgb(0xFFFFFF))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        if this.video_fullscreen {
                                            this.exit_video_fullscreen(window, cx);
                                        } else if this.mini_player_mode {
                                            this.toggle_mini_player(cx);
                                        } else {
                                            this.go_back(cx);
                                        }
                                    }))
                                    .child(if is_vfull {
                                        "⤢ 退出全屏"
                                    } else if app.mini_player_mode {
                                        "⤢ 还原"
                                    } else {
                                        "←"
                                    }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xF3F5F8))
                                    .child(if app.player_loading {
                                        app.player_status.clone()
                                    } else if !app.mpv_snap.has_media {
                                        "▶ 点击左上打开本地视频，或按 Ctrl+K 搜索 B 站视频".into()
                                    } else {
                                        stage_title
                                    }),
                            ),
                    )
                })
                // Top-right Monospace Telemetry HUD Pill
                .when(app.show_hud_pill && !app.mini_player_mode, |d| {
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
                // Long-Press Right Arrow 2.5x Turbo Speed Pill!
                .when(app.turbo_speed_active, |d| {
                    d.child(
                        div()
                            .absolute()
                            .top(px(20.0))
                            .left_0()
                            .right_0()
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(14.0))
                                    .bg(t.accent_blue.opacity(0.92))
                                    .shadow_lg()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0xFFFFFF))
                                    .child("⚡ 2.5x 倍速快进中（松开 → 恢复）"),
                            ),
                    )
                })
                // Center Glass OSD Pill (Volume / Seek / Shortcut feedback!)
                .when_some(app.player_osd.clone(), |d, osd| {
                    d.child(
                        div()
                            .absolute()
                            .top(px(68.0))
                            .left_0()
                            .right_0()
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .px(px(16.0))
                                    .py(px(9.0))
                                    .rounded(px(15.0))
                                    .bg(rgba(0x10141EE0))
                                    .border_1()
                                    .border_color(rgba(0xFFFFFF2A))
                                    .shadow_xl()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .font_family(t.font_mono)
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0xFFFFFF))
                                            .child(osd.text),
                                    )
                                    .when_some(osd.progress, |p_el, ratio| {
                                        p_el.child(
                                            div()
                                                .w(px(136.0))
                                                .h(px(4.0))
                                                .rounded(px(2.0))
                                                .bg(rgba(0xFFFFFF28))
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .w(relative(ratio.clamp(0.0, 1.0)))
                                                        .h_full()
                                                        .bg(t.accent_cyan),
                                                ),
                                        )
                                    }),
                            ),
                    )
                })
                // BiliSponsorBlock Manual Skip Pill (when auto-skip is off)
                .when_some(app.active_sponsor_prompt.clone(), |d, seg| {
                    d.child(
                        div()
                            .id("btn-sb-manual-skip")
                            .absolute()
                            .right(px(22.0))
                            .bottom(px(124.0))
                            .px(px(14.0))
                            .py(px(8.0))
                            .rounded(px(14.0))
                            .bg(rgb(seg.color_hex()))
                            .hover(|s| s.opacity(0.9))
                            .shadow_lg()
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.skip_active_sponsor_now(cx);
                            }))
                            .text_size(px(12.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xFFFFFF))
                            .child(format!(
                                "⏭ 跳过{} ({})",
                                seg.category_cn(),
                                format_time(seg.end_sec)
                            )),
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
                // Floating Audio Workbench Popover with Folme spring entrance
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
                // BOTTOM AUTO-HIDE FLOATING MIUIX GLASS CONTROL BAR + PREVIEW
                // ============================================================
                .when(ctrl_alpha > 0.02, |d| {
                    d.child(
                        div()
                            .id("player-controls-dock")
                            .absolute()
                            .left(px(18.0))
                            .right(px(18.0))
                            .bottom(px(14.0 - ctrl_offset))
                            .opacity(ctrl_alpha)
                            .flex()
                            .flex_col()
                            .gap(px(0.0))
                            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                this.controls_hovering = *hovered;
                                if *hovered {
                                    this.notify_player_mouse_move(cx);
                                }
                            }))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            // VideoShot Hover Thumbnail Preview Card anchored above progress bar!
                            .when_some(hover_preview, |bar, (ratio, ts, sb_tag, thumb)| {
                                let clamped_left = (ratio - 0.08).clamp(0.0, 0.80);
                                bar.child(
                                    div()
                                        .relative()
                                        .w_full()
                                        .h(px(116.0))
                                        .child(
                                            div()
                                                .absolute()
                                                .bottom(px(6.0))
                                                .left(relative(clamped_left))
                                                .p(px(5.0))
                                                .rounded(px(12.0))
                                                .bg(rgba(0x10141EEB))
                                                .border_1()
                                                .border_color(rgba(0xFFFFFF2B))
                                                .shadow_xl()
                                                .flex()
                                                .flex_col()
                                                .items_center()
                                                .gap(px(4.0))
                                                .when_some(thumb, |p, img_h| {
                                                    p.child(
                                                        div()
                                                            .w(px(144.0))
                                                            .h(px(81.0))
                                                            .rounded(px(8.0))
                                                            .overflow_hidden()
                                                            .bg(rgb(0x090B10))
                                                            .child(
                                                                img(img_h)
                                                                    .w_full()
                                                                    .h_full()
                                                                    .object_fit(ObjectFit::Cover),
                                                            ),
                                                    )
                                                })
                                                .child(
                                                    div()
                                                        .px(px(6.0))
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(6.0))
                                                        .font_family(t.font_mono)
                                                        .text_size(px(11.0))
                                                        .text_color(rgb(0xFFFFFF))
                                                        .child(ts)
                                                        .when_some(sb_tag, |el, tag| {
                                                            el.child(
                                                                div()
                                                                    .px(px(5.0))
                                                                    .py(px(1.0))
                                                                    .rounded(px(4.0))
                                                                    .bg(t.accent_green.opacity(0.28))
                                                                    .text_size(px(9.5))
                                                                    .text_color(t.accent_green)
                                                                    .child(tag),
                                                            )
                                                        }),
                                                ),
                                        ),
                                )
                            })
                            // Glowing cyan-blue Rust danmaku density curve flush above bar
                            .child(
                                div()
                                    .w_full()
                                    .h(px(26.0))
                                    .px(px(16.0))
                                    .mb(px(-2.0))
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
                                    .py(px(10.0))
                                    .rounded(px(16.0))
                                    .bg(rgba(0x141414E0))
                                    .border_1()
                                    .border_color(rgba(0xFFFFFF22))
                                    .shadow_lg()
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.0))
                                    // Interactive Progress Bar with exact layout bounds + SponsorBlock + Hover Preview
                                    .child(
                                        div()
                                            .id("player-seek-bar")
                                            .relative()
                                            .w_full()
                                            .h(px(16.0))
                                            .flex()
                                            .items_center()
                                            .cursor_pointer()
                                            .child(
                                                div().absolute().inset_0().child(
                                                    canvas(
                                                        |_, _, _| {},
                                                        move |bounds, _, _, _| {
                                                            let bx: f32 = bounds.origin.x.into();
                                                            let bw: f32 =
                                                                bounds.size.width.into();
                                                            if bw > 10.0 {
                                                                *seek_bounds.lock() = (bx, bw);
                                                            }
                                                        },
                                                    )
                                                    .size_full(),
                                                ),
                                            )
                                            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                                if !hovered {
                                                    this.update_seek_hover(None, cx);
                                                }
                                            }))
                                            .on_mouse_move(cx.listener(
                                                |this, ev: &MouseMoveEvent, _, cx| {
                                                    let (bar_x, bar_w) =
                                                        *this.seek_bar_bounds.lock();
                                                    let x: f32 = ev.position.x.into();
                                                    let ratio = ((x - bar_x) / bar_w.max(1.0))
                                                        .clamp(0.0, 1.0);
                                                    this.update_seek_hover(Some(ratio), cx);
                                                },
                                            ))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(
                                                    |this, ev: &MouseDownEvent, _, cx| {
                                                        cx.stop_propagation();
                                                        let (bar_x, bar_w) =
                                                            *this.seek_bar_bounds.lock();
                                                        let x: f32 = ev.position.x.into();
                                                        let ratio = ((x - bar_x) / bar_w.max(1.0))
                                                            .clamp(0.0, 1.0);
                                                        this.seek_ratio(ratio as f64, cx);
                                                    },
                                                ),
                                            )
                                            .child(
                                                div()
                                                    .relative()
                                                    .w_full()
                                                    .h(px(5.5))
                                                    .rounded(px(3.0))
                                                    .bg(rgba(0xFFFFFF26))
                                                    .overflow_hidden()
                                                    // Played gradient fill
                                                    .child(
                                                        div()
                                                            .w(relative(progress))
                                                            .h_full()
                                                            .rounded(px(3.0))
                                                            .bg(linear_gradient(
                                                                90.0,
                                                                linear_color_stop(
                                                                    t.accent_blue,
                                                                    0.0,
                                                                ),
                                                                linear_color_stop(
                                                                    t.accent_cyan,
                                                                    1.0,
                                                                ),
                                                            )),
                                                    )
                                                    // BiliSponsorBlock colored markers
                                                    .children(sponsor_bars.into_iter().map(
                                                        |(left_r, width_r, hex)| {
                                                            div()
                                                                .absolute()
                                                                .top_0()
                                                                .bottom_0()
                                                                .left(relative(left_r))
                                                                .w(relative(width_r))
                                                                .bg(rgb(hex))
                                                        },
                                                    )),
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
                                                    .gap(px(10.0))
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
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    this.toggle_play_pause(cx);
                                                                },
                                                            ))
                                                            .child(if playing {
                                                                "❚❚"
                                                            } else {
                                                                "▶"
                                                            }),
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
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    if !this.episodes.is_empty() {
                                                                        let next = (this
                                                                            .current_episode
                                                                            + 1)
                                                                            % this.episodes.len();
                                                                        this.switch_episode(
                                                                            next, cx,
                                                                        );
                                                                    }
                                                                },
                                                            ))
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
                                            // Right controls: Quality, Speed, Audio, Danmaku, Mini-Player, Theater, Fullscreen
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(7.0))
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
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    this.toggle_quality_menu(cx);
                                                                },
                                                            ))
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
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    this.cycle_speed(cx);
                                                                },
                                                            ))
                                                            .child(format!(
                                                                "{:.2}x",
                                                                app.mpv_snap.speed
                                                            )),
                                                    )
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
                                                            .gap(px(4.0))
                                                            .font_family(t.font_mono)
                                                            .text_size(px(11.5))
                                                            .text_color(rgb(0xFFFFFF))
                                                            .cursor_pointer()
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    this.toggle_audio_popover(cx);
                                                                },
                                                            ))
                                                            .child(format!(
                                                                "{} {:.0}%",
                                                                if app.mpv_snap.muted {
                                                                    "🔇"
                                                                } else {
                                                                    "🔊"
                                                                },
                                                                app.mpv_snap.volume_pct
                                                            )),
                                                    )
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
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    this.show_danmaku =
                                                                        !this.show_danmaku;
                                                                    cx.notify();
                                                                },
                                                            ))
                                                            .child("弹"),
                                                    )
                                                    // M5-D WinRT OCR button
                                                    .when(!app.mini_player_mode, |el| {
                                                        el.child(
                                                            div()
                                                                .id("btn-ocr-frame")
                                                                .px(px(7.0))
                                                                .h(px(26.0))
                                                                .rounded(px(7.0))
                                                                .hover(|s| s.bg(rgba(0xFFFFFF1C)))
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .font_family(t.font_mono)
                                                                .text_size(px(10.5))
                                                                .text_color(rgb(0xFFFFFF))
                                                                .cursor_pointer()
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.run_pause_frame_ocr(cx);
                                                                }))
                                                                .child("OCR"),
                                                        )
                                                        .child(
                                                            div()
                                                                .id("btn-to-listen")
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
                                                                    this.enter_listen_mode(cx);
                                                                }))
                                                                .child("♫"),
                                                        )
                                                    })
                                                    // Mini-player / PiP mode toggle
                                                    .child(
                                                        div()
                                                            .id("btn-mini-player")
                                                            .w(px(28.0))
                                                            .h(px(28.0))
                                                            .rounded(px(8.0))
                                                            .bg(if app.mini_player_mode {
                                                                t.accent_blue
                                                            } else {
                                                                Hsla::transparent_black()
                                                            })
                                                            .hover(|s| s.bg(rgba(0xFFFFFF1C)))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .text_size(px(13.0))
                                                            .text_color(rgb(0xFFFFFF))
                                                            .cursor_pointer()
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    this.toggle_mini_player(cx);
                                                                },
                                                            ))
                                                            .child("⧉"),
                                                    )
                                                    // Theater toggle
                                                    .when(!app.mini_player_mode, |el| {
                                                        el.child(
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
                                                                .on_click(cx.listener(
                                                                    |this, _, _, cx| {
                                                                        this.toggle_theater_mode(
                                                                            cx,
                                                                        );
                                                                    },
                                                                ))
                                                                .child(if app.theater_mode {
                                                                    "◧"
                                                                } else {
                                                                    "▭"
                                                                }),
                                                        )
                                                    })
                                                    // True Video Fullscreen toggle
                                                    .child(
                                                        div()
                                                            .id("btn-fullscreen")
                                                            .w(px(28.0))
                                                            .h(px(28.0))
                                                            .rounded(px(8.0))
                                                            .bg(if is_vfull {
                                                                t.accent_blue
                                                            } else {
                                                                Hsla::transparent_black()
                                                            })
                                                            .hover(|s| s.bg(rgba(0xFFFFFF1C)))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .text_size(px(13.0))
                                                            .text_color(rgb(0xFFFFFF))
                                                            .cursor_pointer()
                                                            .on_click(cx.listener(
                                                                |this, _, window, cx| {
                                                                    this.toggle_video_fullscreen(
                                                                        window, cx,
                                                                    );
                                                                },
                                                            ))
                                                            .child(if is_vfull { "⤢" } else { "⛶" }),
                                                    ),
                                            ),
                                    ),
                            ),
                    )
                }),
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
