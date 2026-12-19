use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::state::{PiliApp, Route};

/// Ultra-minimal 38px BiliPai-inspired Windows frameless titlebar:
/// Left: Brand badge + name (+ subtle back arrow when nested)
/// Center: Full-width draggable whitespace
/// Right: Minimize / Maximize / Close (supports close-to-tray!)
pub fn render_titlebar(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let can_back = !app.nav_history.is_empty();
    let show_back_inline = can_back
        && matches!(
            app.route,
            Route::Player | Route::UpSpace | Route::Settings | Route::Messages
        );

    div()
        .w_full()
        .h(px(38.0))
        .px(px(14.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        // Left cluster: minimal brand logo + title + optional back arrow
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .id("brand-home")
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(4.0))
                        .py(px(3.0))
                        .rounded(px(8.0))
                        .cursor_pointer()
                        .hover(|s| s.bg(t.bg_card_hover.opacity(0.6)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate(Route::Home, cx);
                        }))
                        .child(
                            div()
                                .w(px(21.0))
                                .h(px(21.0))
                                .rounded(px(6.5))
                                .bg(linear_gradient(
                                    135.0,
                                    linear_color_stop(t.accent_blue, 0.0),
                                    linear_color_stop(t.accent_pink, 1.0),
                                ))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xFFFFFF))
                                .child("P"),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child("PiliNara"),
                        ),
                )
                .when(show_back_inline, |d| {
                    d.child(
                        div()
                            .id("nav-back")
                            .w(px(24.0))
                            .h(px(24.0))
                            .rounded(px(7.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(14.0))
                            .text_color(t.text_secondary)
                            .hover(|s| s.bg(t.bg_card_hover).text_color(t.text_primary))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| this.go_back(cx)))
                            .child("‹"),
                    )
                    .when(!app.nav_forward.is_empty(), |d2| {
                        d2.child(
                            div()
                                .id("nav-fwd")
                                .w(px(24.0))
                                .h(px(24.0))
                                .rounded(px(7.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(14.0))
                                .text_color(t.text_secondary)
                                .hover(|s| s.bg(t.bg_card_hover).text_color(t.text_primary))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| this.go_forward(cx)))
                                .child("›"),
                        )
                    })
                }),
        )
        // Center full-width native draggable region
        .child(
            div()
                .flex_1()
                .h_full()
                .window_control_area(WindowControlArea::Drag),
        )
        // Right cluster: ultra-clean Windows caption buttons
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(2.0))
                .child(
                    div()
                        .id("win-min")
                        .w(px(34.0))
                        .h(px(28.0))
                        .rounded(px(7.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.5))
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
                        .h(px(28.0))
                        .rounded(px(7.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(11.5))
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
                        .h(px(28.0))
                        .rounded(px(7.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.5))
                        .text_color(t.text_secondary)
                        .hover(|s| s.bg(rgb(0xE11D48)).text_color(rgb(0xFFFFFF)))
                        .window_control_area(WindowControlArea::Close)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, window, _| {
                            if this.close_to_tray {
                                crate::win_native::hide_main_window();
                            } else {
                                crate::win_native::shutdown_tray();
                                window.remove_window();
                            }
                        }))
                        .child("×"),
                ),
        )
}
