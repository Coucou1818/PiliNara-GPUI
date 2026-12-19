use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::state::{LibraryTab, PiliApp, Route};
use crate::theme::NavLayout;

/// Adaptive Frosted Navigation Rail / Bottom Dock (inspired by BiliPai `FrostedSideBar` & `DesktopAdaptiveLayoutPolicy.kt`).
/// Supports: Left / Right / Bottom dock + collapsible width + calm low-saturation active pill.
pub fn render_nav_rail(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    match app.nav_layout {
        NavLayout::Bottom => render_bottom_dock(app, cx).into_any_element(),
        NavLayout::Left | NavLayout::Right => render_side_rail(app, cx).into_any_element(),
    }
}

fn nav_entries() -> [(Route, &'static str, &'static str); 6] {
    [
        (Route::Home, "⌂", "推荐"),
        (Route::Dynamic, "◈", "动态"),
        (Route::Library, "↺", "历史"),
        (Route::Listen, "♫", "听视频"),
        (Route::Download, "↓", "离线"),
        (Route::Messages, "✉", "消息"),
    ]
}

fn is_route_active(current: Route, item: Route) -> bool {
    match item {
        Route::Home => matches!(
            current,
            Route::Home | Route::Popular | Route::Bangumi | Route::Live | Route::Player | Route::Weekly
        ),
        other => current == other,
    }
}

fn render_side_rail(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let current = app.route;
    let anim_w = app.anims.nav_rail_width.value.clamp(64.0, 180.0);
    let collapsed = anim_w < 112.0;
    let is_right = app.nav_layout == NavLayout::Right;

    div()
        .w(px(anim_w))
        .flex_shrink_0()
        .h_full()
        .overflow_hidden()
        .when(!is_right, |d| d.ml(px(12.0)))
        .when(is_right, |d| d.mr(px(12.0)))
        .mb(px(12.0))
        .py(px(12.0))
        .px(px(if collapsed { 8.0 } else { 10.0 }))
        .rounded(px(18.0))
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border_subtle)
        .flex()
        .flex_col()
        .justify_between()
        // Top: collapse toggle + primary navigation items
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .when(collapsed, |d| d.justify_center())
                        .when(!collapsed, |d| d.justify_between().px(px(6.0)))
                        .child(
                            div()
                                .id("rail-collapse-btn")
                                .w(px(34.0))
                                .h(px(32.0))
                                .rounded(px(10.0))
                                .hover(|s| s.bg(t.bg_card_hover))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(15.0))
                                .text_color(t.text_secondary)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_nav_collapsed(cx);
                                }))
                                .child("◧"),
                        )
                        .when(!collapsed, |d| {
                            d.child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(t.text_muted)
                                    .child(if crate::theme::is_portable_mode() {
                                        "便携版"
                                    } else {
                                        "导航"
                                    }),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .children(nav_entries().into_iter().map(|(route, icon, label)| {
                            let active = is_route_active(current, route);
                            let bg = if active {
                                t.nav_active_bg
                            } else {
                                Hsla::transparent_black()
                            };
                            let fg = if active {
                                t.nav_active_fg
                            } else {
                                t.text_secondary
                            };
                            let unread = if route == Route::Messages {
                                app.unread_msg_count
                            } else {
                                0
                            };

                            div()
                                .id(SharedString::from(format!("rail-{label}")))
                                .relative()
                                .w_full()
                                .h(px(42.0))
                                .px(px(if collapsed { 0.0 } else { 14.0 }))
                                .rounded(px(13.0))
                                .bg(bg)
                                .hover(move |s| {
                                    if active {
                                        s.bg(bg)
                                    } else {
                                        s.bg(t.bg_card_hover.opacity(0.75))
                                    }
                                })
                                .flex()
                                .items_center()
                                .when(collapsed, |d| d.justify_center())
                                .when(!collapsed, |d| d.gap(px(12.0)))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if route == Route::Library {
                                        this.library_tab = LibraryTab::History;
                                    }
                                    this.navigate(route, cx);
                                }))
                                .child(
                                    div()
                                        .w(px(20.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(16.0))
                                        .text_color(fg)
                                        .child(icon),
                                )
                                .when(!collapsed, |d| {
                                    d.child(
                                        div()
                                            .flex_1()
                                            .text_size(px(13.5))
                                            .font_weight(if active {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(fg)
                                            .child(label),
                                    )
                                })
                                .when(unread > 0, |d| {
                                    d.child(
                                        div()
                                            .px(px(6.0))
                                            .py(px(1.0))
                                            .rounded_full()
                                            .bg(t.accent_pink)
                                            .font_family(t.font_mono)
                                            .text_size(px(10.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(0xFFFFFF))
                                            .child(if unread > 99 {
                                                "99+".into()
                                            } else {
                                                format!("{unread}")
                                            }),
                                    )
                                })
                        })),
                ),
        )
        // Bottom: cycle dock layout (⇄) + quick open local file / theme toggle
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .id("rail-theme-quick")
                        .w_full()
                        .h(px(36.0))
                        .px(px(if collapsed { 0.0 } else { 14.0 }))
                        .rounded(px(11.0))
                        .hover(|s| s.bg(t.bg_card_hover.opacity(0.75)))
                        .flex()
                        .items_center()
                        .when(collapsed, |d| d.justify_center())
                        .when(!collapsed, |d| d.gap(px(10.0)))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_theme(cx);
                        }))
                        .child(
                            div()
                                .text_size(px(14.5))
                                .text_color(t.text_secondary)
                                .child(if t.is_dark { "☾" } else { "☀" }),
                        )
                        .when(!collapsed, |d| {
                            d.child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(t.text_secondary)
                                    .child(if t.is_dark { "深色外观" } else { "浅色外观" }),
                            )
                        }),
                )
                .child(
                    div()
                        .id("rail-dock-cycle")
                        .w_full()
                        .h(px(36.0))
                        .px(px(if collapsed { 0.0 } else { 14.0 }))
                        .rounded(px(11.0))
                        .hover(|s| s.bg(t.bg_card_hover.opacity(0.75)))
                        .flex()
                        .items_center()
                        .when(collapsed, |d| d.justify_center())
                        .when(!collapsed, |d| d.gap(px(10.0)))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            let next = this.nav_layout.next();
                            this.set_nav_layout(next, cx);
                        }))
                        .child(
                            div()
                                .text_size(px(14.0))
                                .text_color(t.text_secondary)
                                .child("⇄"),
                        )
                        .when(!collapsed, |d| {
                            d.child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(t.text_muted)
                                    .child(format!("停靠：{}", app.nav_layout.short_label())),
                            )
                        }),
                ),
        )
}

fn render_bottom_dock(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let current = app.route;

    div()
        .w_full()
        .pb(px(12.0))
        .flex()
        .justify_center()
        .child(
            div()
                .h(px(54.0))
                .px(px(12.0))
                .rounded(px(22.0))
                .bg(t.bg_surface)
                .border_1()
                .border_color(t.border_subtle)
                .shadow_lg()
                .flex()
                .items_center()
                .gap(px(6.0))
                .children(nav_entries().into_iter().map(|(route, icon, label)| {
                    let active = is_route_active(current, route);
                    let bg = if active {
                        t.nav_active_bg
                    } else {
                        Hsla::transparent_black()
                    };
                    let fg = if active {
                        t.nav_active_fg
                    } else {
                        t.text_secondary
                    };
                    let unread = if route == Route::Messages {
                        app.unread_msg_count
                    } else {
                        0
                    };
                    div()
                        .id(SharedString::from(format!("dock-{label}")))
                        .h(px(38.0))
                        .px(px(14.0))
                        .rounded(px(14.0))
                        .bg(bg)
                        .hover(move |s| {
                            if active {
                                s.bg(bg)
                            } else {
                                s.bg(t.bg_card_hover)
                            }
                        })
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if route == Route::Library {
                                this.library_tab = LibraryTab::History;
                            }
                            this.navigate(route, cx);
                        }))
                        .child(div().text_size(px(14.5)).text_color(fg).child(icon))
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
                        .when(unread > 0, |d| {
                            d.child(
                                div()
                                    .px(px(5.0))
                                    .py(px(1.0))
                                    .rounded_full()
                                    .bg(t.accent_pink)
                                    .font_family(t.font_mono)
                                    .text_size(px(9.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0xFFFFFF))
                                    .child(if unread > 99 {
                                        "99+".into()
                                    } else {
                                        format!("{unread}")
                                    }),
                            )
                        })
                }))
                .child(div().w(px(1.0)).h(px(24.0)).mx(px(4.0)).bg(t.border_subtle))
                .child(
                    div()
                        .id("dock-cycle-btn")
                        .w(px(36.0))
                        .h(px(36.0))
                        .rounded(px(12.0))
                        .hover(|s| s.bg(t.bg_card_hover))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(14.0))
                        .text_color(t.text_secondary)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            let next = this.nav_layout.next();
                            this.set_nav_layout(next, cx);
                        }))
                        .child("⇄"),
                ),
        )
}
