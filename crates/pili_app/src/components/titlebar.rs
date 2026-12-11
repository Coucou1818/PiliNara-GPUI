use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::state::{PiliApp, Route};

/// 48px Frameless Windows Miuix Top Titlebar (matching Mockup 4 global shell).
pub fn render_titlebar(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let can_back = !app.nav_history.is_empty();
    let can_fwd = !app.nav_forward.is_empty();
    let rust_pill_text = if app.rust_core.throughput_mbps >= 0.1 {
        format!(
            "Rust {}T · {:.1} MB/s",
            app.rust_core.concurrency, app.rust_core.throughput_mbps
        )
    } else {
        format!(
            "Rust {}T · {}ms",
            app.rust_core.concurrency, app.rust_core.best_latency_ms
        )
    };
    let search_placeholder: SharedString = if app.search_query.is_empty() {
        "搜索 B 站视频、UP主 或粘贴 BV 号直达...".into()
    } else {
        app.search_query.clone().into()
    };

    div()
        .w_full()
        .h(px(48.0))
        .px(px(14.0))
        .bg(t.bg_canvas)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        // Left cluster: Brand logo + Back/Forward
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .id("brand-home")
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(6.0))
                        .py(px(4.0))
                        .rounded(px(10.0))
                        .cursor_pointer()
                        .hover(|s| s.bg(t.bg_card))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate(Route::Home, cx);
                        }))
                        .child(
                            div()
                                .w(px(26.0))
                                .h(px(26.0))
                                .rounded(px(8.0))
                                .bg(linear_gradient(
                                    135.0,
                                    linear_color_stop(t.accent_blue, 0.0),
                                    linear_color_stop(t.accent_pink, 1.0),
                                ))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xFFFFFF))
                                .child("P"),
                        )
                        .child(
                            div()
                                .text_size(px(14.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(t.text_primary)
                                .child("PiliNara"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .ml(px(6.0))
                        .child(
                            div()
                                .id("nav-back")
                                .w(px(28.0))
                                .h(px(28.0))
                                .rounded(px(8.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(14.0))
                                .text_color(if can_back {
                                    t.text_primary
                                } else {
                                    t.text_muted
                                })
                                .when(can_back, |d| {
                                    d.cursor_pointer().hover(|s| s.bg(t.bg_card))
                                })
                                .on_click(cx.listener(|this, _, _, cx| this.go_back(cx)))
                                .child("‹"),
                        )
                        .child(
                            div()
                                .id("nav-fwd")
                                .w(px(28.0))
                                .h(px(28.0))
                                .rounded(px(8.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(14.0))
                                .text_color(if can_fwd {
                                    t.text_primary
                                } else {
                                    t.text_muted
                                })
                                .when(can_fwd, |d| {
                                    d.cursor_pointer().hover(|s| s.bg(t.bg_card))
                                })
                                .on_click(cx.listener(|this, _, _, cx| this.go_forward(cx)))
                                .child("›"),
                        ),
                ),
        )
        // Center draggable region + Miuix pill search bar (Ctrl+K)
        .child(
            div()
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .window_control_area(WindowControlArea::Drag)
                .child(
                    div()
                        .id("global-search-bar")
                        .w(px(410.0))
                        .h(px(34.0))
                        .px(px(14.0))
                        .rounded(px(17.0))
                        .bg(t.bg_card)
                        .border_1()
                        .border_color(t.border_subtle)
                        .hover(|s| s.border_color(t.border_glass).bg(t.bg_card_hover))
                        .flex()
                        .items_center()
                        .justify_between()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_command_palette(window, cx);
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(t.text_muted)
                                        .child("🔍"),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(if app.search_query.is_empty() {
                                            t.text_muted
                                        } else {
                                            t.text_primary
                                        })
                                        .child(search_placeholder),
                                ),
                        )
                        .child(
                            div()
                                .px(px(7.0))
                                .py(px(2.0))
                                .rounded(px(6.0))
                                .bg(t.bg_elevated)
                                .border_1()
                                .border_color(t.border_subtle)
                                .font_family(t.font_mono)
                                .text_size(px(10.5))
                                .text_color(t.text_secondary)
                                .child("Ctrl+K"),
                        ),
                ),
        )
        // Right cluster: Open Local Video + Rust Telemetry Pill + Windows Controls
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .id("titlebar-open-local")
                        .h(px(30.0))
                        .px(px(10.0))
                        .rounded(px(10.0))
                        .bg(t.bg_card)
                        .border_1()
                        .border_color(t.border_subtle)
                        .hover(|s| s.bg(t.bg_card_hover).border_color(t.border_glass))
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .cursor_pointer()
                        .text_size(px(12.0))
                        .text_color(t.text_secondary)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_local_file_dialog(cx);
                        }))
                        .child("打开本地视频"),
                )
                .child(
                    div()
                        .id("rust-telemetry-pill")
                        .h(px(30.0))
                        .px(px(11.0))
                        .rounded(px(10.0))
                        .bg(t.bg_card)
                        .border_1()
                        .border_color(t.border_subtle)
                        .hover(|s| s.bg(t.bg_card_hover).border_color(t.border_glass))
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.settings_cat = crate::state::SettingsCategory::RustCore;
                            this.navigate(Route::Settings, cx);
                        }))
                        .child(
                            div()
                                .w(px(7.0))
                                .h(px(7.0))
                                .rounded_full()
                                .bg(t.accent_green),
                        )
                        .child(
                            div()
                                .font_family(t.font_mono)
                                .text_size(px(11.5))
                                .text_color(t.text_secondary)
                                .child(rust_pill_text),
                        ),
                )
                // Native Windows Minimize / Maximize / Close
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.0))
                        .ml(px(6.0))
                        .child(
                            div()
                                .id("win-min")
                                .w(px(34.0))
                                .h(px(30.0))
                                .rounded(px(8.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(13.0))
                                .text_color(t.text_secondary)
                                .hover(|s| s.bg(t.bg_card_hover).text_color(t.text_primary))
                                .window_control_area(WindowControlArea::Min)
                                .cursor_pointer()
                                .on_click(|_, window, _| window.minimize_window())
                                .child("—"),
                        )
                        .child(
                            div()
                                .id("win-max")
                                .w(px(34.0))
                                .h(px(30.0))
                                .rounded(px(8.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(12.0))
                                .text_color(t.text_secondary)
                                .hover(|s| s.bg(t.bg_card_hover).text_color(t.text_primary))
                                .window_control_area(WindowControlArea::Max)
                                .cursor_pointer()
                                .on_click(|_, window, _| window.zoom_window())
                                .child("□"),
                        )
                        .child(
                            div()
                                .id("win-close")
                                .w(px(34.0))
                                .h(px(30.0))
                                .rounded(px(8.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(14.0))
                                .text_color(t.text_secondary)
                                .hover(|s| s.bg(rgb(0xE11D48)).text_color(rgb(0xFFFFFF)))
                                .window_control_area(WindowControlArea::Close)
                                .cursor_pointer()
                                .on_click(|_, window, _| window.remove_window())
                                .child("×"),
                        ),
                ),
        )
}
