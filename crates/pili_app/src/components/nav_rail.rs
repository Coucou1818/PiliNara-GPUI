use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::state::{PiliApp, Route};

/// 68px Floating Miuix Squircle Left Navigation Rail (matching Mockup 4).
pub fn render_nav_rail(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let current = app.route;

    let nav_items: [(Route, &'static str, &'static str, bool); 7] = [
        (Route::Home, "★", "推荐", false),
        (Route::Dynamic, "◎", "动态", true),
        (Route::Popular, "▲", "热门", false),
        (Route::Bangumi, "▣", "番剧", false),
        (Route::Live, "◉", "直播", false),
        (Route::Library, "▤", "片库", false),
        (Route::Download, "↓", "缓存", false),
    ];

    let show_rail_pill = current.rail_index().is_some();
    // Each item is 46px tall + 7px gap = 53px pitch; Folme spring glides smoothly!
    let pill_top = app.anims.nav_pill_idx.value * 53.0;

    div()
        .w(px(68.0))
        .flex_shrink_0()
        .h_full()
        .ml(px(12.0))
        .mb(px(12.0))
        .py(px(14.0))
        .rounded(px(22.0))
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border_subtle)
        .shadow_md()
        .flex()
        .flex_col()
        .items_center()
        .justify_between()
        // Top: Avatar + Primary nav
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.0))
                // User avatar (real Bilibili avatar when logged in, click opens QR login/profile modal)
                .child({
                    let avatar_img = app.user_avatar.clone();
                    let is_login = app.user.is_login;
                    let initial: SharedString = if is_login {
                        app.user
                            .uname
                            .chars()
                            .next()
                            .map(|c| c.to_string())
                            .unwrap_or_else(|| "U".into())
                            .into()
                    } else {
                        "登录".into()
                    };
                    div()
                        .id("rail-avatar")
                        .relative()
                        .w(px(40.0))
                        .h(px(40.0))
                        .mb(px(6.0))
                        .rounded_full()
                        .bg(linear_gradient(
                            135.0,
                            linear_color_stop(t.accent_cyan, 0.0),
                            linear_color_stop(t.accent_blue, 1.0),
                        ))
                        .border_2()
                        .border_color(if is_login {
                            t.accent_blue
                        } else {
                            t.border_glass
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_login_modal(cx);
                        }))
                        .child(match avatar_img {
                            Some(av) => div()
                                .size_full()
                                .rounded_full()
                                .overflow_hidden()
                                .child(img(av).w_full().h_full().object_fit(ObjectFit::Cover))
                                .into_any_element(),
                            None => div()
                                .text_size(px(if is_login { 15.0 } else { 11.0 }))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xFFFFFF))
                                .child(initial)
                                .into_any_element(),
                        })
                        .child(
                            div()
                                .absolute()
                                .right(px(0.0))
                                .bottom(px(0.0))
                                .w(px(11.0))
                                .h(px(11.0))
                                .rounded_full()
                                .bg(if is_login {
                                    t.accent_green
                                } else {
                                    t.text_muted
                                })
                                .border_2()
                                .border_color(t.bg_surface),
                        )
                })
                .child(
                    div()
                        .relative()
                        .w(px(50.0))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(7.0))
                        // HyperOS Miuix Folme Spring Gliding Active Indicator Pill
                        .when(show_rail_pill, |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .top(px(pill_top))
                                    .left_0()
                                    .w(px(50.0))
                                    .h(px(46.0))
                                    .rounded(px(14.0))
                                    .bg(linear_gradient(
                                        135.0,
                                        linear_color_stop(t.accent_blue, 0.0),
                                        linear_color_stop(t.accent_cyan, 1.0),
                                    ))
                                    .shadow_md(),
                            )
                        })
                        .children(nav_items.into_iter().map(|(route, icon, label, has_dot)| {
                            let active = current == route
                                || (route == Route::Home && current == Route::Player);
                            let fg = if active {
                                rgb(0xFFFFFF).into()
                            } else {
                                t.text_secondary
                            };
                            let hover_bg = if active {
                                Hsla::transparent_black()
                            } else {
                                t.bg_card_hover
                            };

                            div()
                                .id(SharedString::from(format!("rail-{label}")))
                                .relative()
                                .w(px(50.0))
                                .h(px(46.0))
                                .rounded(px(14.0))
                                .hover(move |s| s.bg(hover_bg))
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap(px(3.0))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.navigate(route, cx);
                                }))
                                .child(div().text_size(px(16.0)).text_color(fg).child(icon))
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .font_weight(if active {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(fg)
                                        .child(label),
                                )
                                .when(has_dot && !active, |d| {
                                    d.child(
                                        div()
                                            .absolute()
                                            .top(px(8.0))
                                            .right(px(11.0))
                                            .w(px(6.0))
                                            .h(px(6.0))
                                            .rounded_full()
                                            .bg(t.accent_pink),
                                    )
                                })
                        })),
                ),
        )
        // Bottom: Theme Toggle + Settings
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .id("rail-theme-toggle")
                        .w(px(44.0))
                        .h(px(40.0))
                        .rounded(px(13.0))
                        .hover(|s| s.bg(t.bg_card_hover))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(16.0))
                        .text_color(t.text_secondary)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_theme(cx)))
                        .child(if t.is_dark { "☾" } else { "☀" }),
                )
                .child({
                    let active = current == Route::Settings;
                    let bg = if active {
                        t.accent_blue
                    } else {
                        Hsla::transparent_black()
                    };
                    let fg = if active {
                        rgb(0xFFFFFF).into()
                    } else {
                        t.text_secondary
                    };
                    let hover_bg = if active {
                        t.accent_blue
                    } else {
                        t.bg_card_hover
                    };

                    div()
                        .id("rail-settings")
                        .w(px(50.0))
                        .h(px(50.0))
                        .rounded(px(15.0))
                        .bg(bg)
                        .hover(move |s| s.bg(hover_bg))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(2.0))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate(Route::Settings, cx);
                        }))
                        .child(div().text_size(px(16.0)).text_color(fg).child("⚙"))
                        .child(div().text_size(px(10.5)).text_color(fg).child("设置"))
                }),
        )
}
