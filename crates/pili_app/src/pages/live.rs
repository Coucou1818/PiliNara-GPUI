use gpui::prelude::FluentBuilder;
use gpui::*;
use pili_bili::format_count;

use crate::components::audio_popover::render_audio_popover;
use crate::components::miuix::{glass_pill, miuix_card};
use crate::covers::generate_cover;
use crate::state::PiliApp;

/// Bilibili Live Plaza + Live Theater Cockpit powered by `pili_core::live_danmaku` (Rust WS Brotli/Zlib).
pub fn render_live_page(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    if app.active_live.is_some() {
        render_live_room_cockpit(app, cx).into_any_element()
    } else {
        render_live_plaza(app, cx).into_any_element()
    }
}

fn render_live_plaza(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    div()
        .id("live-plaza-scroll")
        .flex_1()
        .h_full()
        .overflow_y_scroll()
        .px(px(22.0))
        .pb(px(28.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        // Hero Header Card
        .child(
            miuix_card(t)
                .px(px(18.0))
                .py(px(14.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .w(px(9.0))
                                        .h(px(9.0))
                                        .rounded_full()
                                        .bg(t.accent_pink),
                                )
                                .child(
                                    div()
                                        .text_size(px(16.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(t.text_primary)
                                        .child("哔哩哔哩直播广场"),
                                )
                                .child(
                                    div()
                                        .px(px(8.0))
                                        .py(px(2.0))
                                        .rounded(px(6.0))
                                        .bg(t.accent_green_soft)
                                        .font_family(t.font_mono)
                                        .text_size(px(10.5))
                                        .text_color(t.accent_green)
                                        .child("Rust Brotli/Zlib WS 弹幕引擎就绪"),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(t.text_secondary)
                                .child("点击任意直播间即刻直连超清直播流，并由 pili_core 后台线程高并发解压实时弹幕"),
                        ),
                )
                .child(
                    div()
                        .id("btn-refresh-live")
                        .h(px(34.0))
                        .px(px(14.0))
                        .rounded(px(11.0))
                        .bg(t.accent_blue)
                        .hover(|s| s.bg(rgb(0x3B8BFF)))
                        .flex()
                        .items_center()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xFFFFFF))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.load_live_rooms(true, cx);
                        }))
                        .child(if app.live_loading {
                            "↻ 刷新中..."
                        } else {
                            "↻ 换一批直播间"
                        }),
                ),
        )
        .when_some(app.live_error.clone(), |d, err| {
            d.child(
                miuix_card(t)
                    .px(px(16.0))
                    .py(px(12.0))
                    .border_color(rgba(0xE11D4866))
                    .text_size(px(12.5))
                    .text_color(rgb(0xFB7185))
                    .child(err),
            )
        })
        // 4-column Live Room Grid
        .child(
            div()
                .w_full()
                .grid()
                .grid_cols(4)
                .gap(px(16.0))
                .children(app.live_rooms.iter().enumerate().map(|(idx, room)| {
                    let room_clone = room.clone();
                    let cover = app
                        .cover_cache
                        .get(&room.cover)
                        .cloned()
                        .unwrap_or_else(|| generate_cover(idx % 8, 320, 180));
                    let online_txt = format!("🔥 {}", format_count(room.online));

                    miuix_card(t)
                        .id(SharedString::from(format!("live-room-{idx}")))
                        .p(px(10.0))
                        .flex()
                        .flex_col()
                        .gap(px(9.0))
                        .cursor_pointer()
                        .hover(|s| s.bg(t.bg_card_hover).border_color(t.border_glass))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_live_room(room_clone.clone(), cx);
                        }))
                        .child(
                            div()
                                .relative()
                                .w_full()
                                .h(px(150.0))
                                .rounded(px(13.0))
                                .overflow_hidden()
                                .bg(t.bg_elevated)
                                .child(img(cover).w_full().h_full().object_fit(ObjectFit::Cover))
                                .child(
                                    div()
                                        .absolute()
                                        .top(px(8.0))
                                        .left(px(8.0))
                                        .px(px(8.0))
                                        .py(px(2.0))
                                        .rounded(px(7.0))
                                        .bg(rgba(0xE11D48E0))
                                        .font_family(t.font_mono)
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xFFFFFF))
                                        .child("● LIVE"),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .left(px(8.0))
                                        .bottom(px(8.0))
                                        .child(glass_pill(room.area_name.clone(), t, false)),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .right(px(8.0))
                                        .bottom(px(8.0))
                                        .child(glass_pill(online_txt, t, true)),
                                ),
                        )
                        .child(
                            div()
                                .px(px(2.0))
                                .h(px(38.0))
                                .overflow_hidden()
                                .text_size(px(13.0))
                                .line_height(px(19.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child(room.title.clone()),
                        )
                        .child(
                            div()
                                .px(px(2.0))
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_size(px(11.5))
                                .text_color(t.text_muted)
                                .child(room.uname.clone())
                                .child(format!("房间 {}", room.room_id)),
                        )
                })),
        )
}

fn render_live_room_cockpit(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let live = app.active_live.as_ref().unwrap();
    let stats = &app.live_engine_stats;
    let stage_img = app
        .video_frame_img
        .clone()
        .unwrap_or_else(|| app.stage_backdrop.clone());
    let anchor_avatar = app.resolve_avatar(&live.face);
    let playing = app.effective_playing();
    let is_vfull = app.video_fullscreen;

    // Active floating live danmaku arrived within the last 7.5 seconds
    let floating_live_dm: Vec<(f32, f32, u32, SharedString)> = if app.show_danmaku {
        app.live_messages
            .iter()
            .rev()
            .take(18)
            .filter_map(|m| {
                let elapsed = m.arrived_at.elapsed().as_secs_f32();
                if elapsed > 7.5 {
                    return None;
                }
                let ratio = (elapsed / 7.5).clamp(0.0, 1.0);
                let left = 920.0 - ratio * 1080.0;
                let top = 26.0 + (m.track as f32) * 34.0;
                Some((top, left, m.color_rgb, m.text.clone()))
            })
            .collect()
    } else {
        Vec::new()
    };

    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .px(if is_vfull { px(0.0) } else { px(16.0) })
        .pb(if is_vfull { px(0.0) } else { px(14.0) })
        .pt(if is_vfull { px(0.0) } else { px(4.0) })
        .flex()
        .gap(if is_vfull { px(0.0) } else { px(14.0) })
        // LEFT: Live Video Stage + Floating Live Danmaku + Glass Control Bar
        .child(
            div()
                .id("live-stage")
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .rounded(if is_vfull { px(0.0) } else { px(16.0) })
                .overflow_hidden()
                .bg(rgb(0x000000))
                .when(!is_vfull, |d| d.border_1().border_color(t.border_subtle))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                        if this.show_audio_popover {
                            this.show_audio_popover = false;
                            this.anims.audio_popover.set_target(0.0);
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
                    this.set_volume_pct(this.mpv_snap.volume_pct + step, cx);
                }))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .child(img(stage_img).w_full().h_full().object_fit(ObjectFit::Contain)),
                )
                // Live floating Rust danmaku (non-wrapping, silky 60fps)
                .when(app.show_danmaku && !floating_live_dm.is_empty(), |d| {
                    d.children(floating_live_dm.into_iter().map(|(top, left, col, text)| {
                        div()
                            .absolute()
                            .top(px(top))
                            .left(px(left))
                            .whitespace_nowrap()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(col))
                            .child(text)
                    }))
                })
                // Top-left Back to Live Plaza pill
                .child(
                    div()
                        .id("live-back-plaza")
                        .absolute()
                        .top(px(14.0))
                        .left(px(16.0))
                        .px(px(12.0))
                        .py(px(7.0))
                        .rounded(px(12.0))
                        .bg(rgba(0x10141DD4))
                        .border_1()
                        .border_color(rgba(0xFFFFFF24))
                        .hover(|s| s.bg(t.accent_blue))
                        .cursor_pointer()
                        .text_size(px(12.0))
                        .text_color(rgb(0xFFFFFF))
                        .on_click(cx.listener(|this, _, window, cx| {
                            if this.video_fullscreen {
                                this.exit_video_fullscreen(window, cx);
                            } else {
                                this.close_active_live(true);
                                cx.notify();
                            }
                        }))
                        .child(if is_vfull {
                            "⤢ 退出全屏"
                        } else {
                            "← 返回直播广场"
                        }),
                )
                // Top-right Live Rust Engine Telemetry Pill
                .child(
                    div()
                        .absolute()
                        .top(px(14.0))
                        .right(px(16.0))
                        .px(px(12.0))
                        .py(px(7.0))
                        .rounded(px(12.0))
                        .bg(rgba(0x10141DD0))
                        .border_1()
                        .border_color(rgba(0xFFFFFF1F))
                        .flex()
                        .flex_col()
                        .items_end()
                        .gap(px(2.0))
                        .font_family(t.font_mono)
                        .text_size(px(11.0))
                        .text_color(rgb(0xF3F5F8))
                        .child(format!(
                            "LIVE {} · {}x{} {:.0}fps",
                            live.room_id,
                            app.mpv_snap.video_width,
                            app.mpv_snap.video_height,
                            app.mpv_snap.fps
                        ))
                        .child(
                            div()
                                .text_color(if stats.connected {
                                    t.accent_green
                                } else {
                                    t.accent_cyan
                                })
                                .child(format!(
                                    "WS {} · 收包 {} · 丢弃 {}",
                                    if stats.connected { "已连" } else { "连接中" },
                                    stats.kept,
                                    stats.dropped
                                )),
                        ),
                )
                // Audio Workbench Popover
                .when(app.show_audio_popover, |d| {
                    d.child(
                        div()
                            .absolute()
                            .right(px(54.0))
                            .bottom(px(84.0))
                            .child(render_audio_popover(app, cx)),
                    )
                })
                // Bottom Frosted Glass Live Control Bar
                .child(
                    div()
                        .absolute()
                        .left(px(18.0))
                        .right(px(18.0))
                        .bottom(px(14.0))
                        .px(px(16.0))
                        .py(px(11.0))
                        .rounded(px(18.0))
                        .bg(rgba(0x141822D9))
                        .border_1()
                        .border_color(rgba(0xFFFFFF24))
                        .shadow_lg()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .id("live-play-pause")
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
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(7.0))
                                        .bg(rgba(0xE11D48D0))
                                        .font_family(t.font_mono)
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xFFFFFF))
                                        .child("● 直播中"),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(0xF3F5F8))
                                        .child(live.title.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .id("live-switch-line")
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(8.0))
                                        .bg(rgba(0xFFFFFF18))
                                        .hover(|s| s.bg(t.accent_blue))
                                        .font_family(t.font_mono)
                                        .text_size(px(11.0))
                                        .text_color(rgb(0xFFFFFF))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.switch_live_stream(cx);
                                        }))
                                        .child(format!(
                                            "线路 {}/{}",
                                            app.active_live_stream_idx + 1,
                                            live.stream_urls.len().max(1)
                                        )),
                                )
                                .child(
                                    div()
                                        .id("live-audio-eq")
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(8.0))
                                        .bg(if app.show_audio_popover {
                                            t.accent_blue
                                        } else {
                                            rgba(0xFFFFFF18).into()
                                        })
                                        .hover(|s| s.bg(t.accent_blue))
                                        .font_family(t.font_mono)
                                        .text_size(px(11.5))
                                        .text_color(rgb(0xFFFFFF))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_audio_popover(cx);
                                        }))
                                        .child(format!("🔊 {:.0}% · EQ", app.mpv_snap.volume_pct)),
                                )
                                .child(
                                    div()
                                        .id("live-dm-toggle")
                                        .px(px(9.0))
                                        .py(px(4.0))
                                        .rounded(px(8.0))
                                        .bg(if app.show_danmaku {
                                            t.accent_blue
                                        } else {
                                            rgba(0xFFFFFF18).into()
                                        })
                                        .text_size(px(11.5))
                                        .text_color(rgb(0xFFFFFF))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.show_danmaku = !this.show_danmaku;
                                            cx.notify();
                                        }))
                                        .child("弹"),
                                )
                                .child(
                                    div()
                                        .id("live-fullscreen")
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
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.toggle_video_fullscreen(window, cx);
                                        }))
                                        .child(if is_vfull { "⤢" } else { "⛶" }),
                                ),
                        ),
                ),
        )
        // RIGHT: Anchor Card + High-Concurrency Rust Live Chat Feed (hidden in true video fullscreen!)
        .when(!is_vfull, |outer| {
            outer.child(
            div()
                .w(px(356.0))
                .flex_shrink_0()
                .h_full()
                .rounded(px(16.0))
                .bg(t.bg_surface)
                .border_1()
                .border_color(t.border_subtle)
                .p(px(14.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                // Anchor info card
                .child(
                    miuix_card(t)
                        .p(px(12.0))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .w(px(40.0))
                                .h(px(40.0))
                                .rounded_full()
                                .overflow_hidden()
                                .bg(t.accent_pink)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(match anchor_avatar {
                                    Some(av) => img(av)
                                        .w_full()
                                        .h_full()
                                        .rounded_full()
                                        .object_fit(ObjectFit::Cover)
                                        .into_any_element(),
                                    None => div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xFFFFFF))
                                        .child("播")
                                        .into_any_element(),
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .overflow_hidden()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(t.text_primary)
                                        .child(live.uname.clone()),
                                )
                                .child(
                                    div()
                                        .font_family(t.font_mono)
                                        .text_size(px(11.0))
                                        .text_color(t.text_muted)
                                        .child(format!(
                                            "人气 {} · 房间 {}",
                                            format_count(live.online),
                                            live.room_id
                                        )),
                                ),
                        ),
                )
                // Rust Live Engine Status Strip
                .child(
                    div()
                        .px(px(12.0))
                        .py(px(8.0))
                        .rounded(px(12.0))
                        .bg(t.bg_card)
                        .border_1()
                        .border_color(t.border_subtle)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.0))
                                .child(
                                    div()
                                        .w(px(7.0))
                                        .h(px(7.0))
                                        .rounded_full()
                                        .bg(if stats.connected {
                                            t.accent_green
                                        } else {
                                            t.accent_cyan
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(t.text_primary)
                                        .child(if stats.connected {
                                            "Rust 高并发弹幕已连接"
                                        } else {
                                            "正在握手 WebSocket..."
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .font_family(t.font_mono)
                                .text_size(px(10.5))
                                .text_color(t.text_muted)
                                .child(format!("重连 {}", stats.reconnects)),
                        ),
                )
                // Scrollable Real-time Chat Messages
                .child(
                    div()
                        .id("live-chat-scroll")
                        .flex_1()
                        .w_full()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(7.0))
                        .when(app.live_messages.is_empty(), |d| {
                            d.child(
                                div()
                                    .p(px(14.0))
                                    .text_size(px(12.0))
                                    .text_color(t.text_muted)
                                    .child("等待直播间弹幕流入（由 pili_core::live_danmaku 后台 Brotli/Zlib 实时解包）..."),
                            )
                        })
                        .children(app.live_messages.iter().rev().take(80).map(|m| {
                            div()
                                .px(px(10.0))
                                .py(px(7.0))
                                .rounded(px(11.0))
                                .bg(if m.is_gift {
                                    rgba(0xFF5CA81E)
                                } else {
                                    t.bg_card.into()
                                })
                                .border_1()
                                .border_color(if m.is_gift {
                                    rgba(0xFF5CA844)
                                } else {
                                    t.border_subtle.into()
                                })
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if m.is_gift {
                                            t.accent_pink
                                        } else {
                                            t.accent_cyan
                                        })
                                        .child(m.uname.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .line_height(px(17.5))
                                        .text_color(t.text_primary)
                                        .child(m.text.clone()),
                                )
                        })),
                ),
            )
        })
}
