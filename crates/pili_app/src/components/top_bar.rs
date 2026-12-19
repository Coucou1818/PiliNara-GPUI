use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::state::{PiliApp, Route};

/// Integrated BiliPai-style frosted capsule header inside the main content pane:
/// [Avatar] [Capsule Search Input (Ctrl+K)] [Local Video] [Messages] [Settings]
/// Plus centered floating pill segmented tabs on browse routes.
pub fn render_content_top_bar(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let is_login = app.user.is_login;
    let avatar_img = app.user_avatar.clone();
    let initial: SharedString = if is_login {
        app.user
            .uname
            .chars()
            .next()
            .map(|c| c.to_string())
            .unwrap_or_else(|| "U".into())
            .into()
    } else {
        "登".into()
    };

    let show_segmented_tabs = matches!(
        app.route,
        Route::Home | Route::Popular | Route::Bangumi | Route::Live | Route::Weekly
    );

    let tabs: [(Route, &'static str); 5] = [
        (Route::Home, "推荐"),
        (Route::Popular, "热门"),
        (Route::Weekly, "每周必看"),
        (Route::Bangumi, "番剧"),
        (Route::Live, "直播"),
    ];

    div()
        .w_full()
        .px(px(16.0))
        .pt(px(12.0))
        .pb(px(4.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        // Row 1: Integrated [Avatar] [Search Capsule] [Local] [Bell] [Settings]
        .child(
            div()
                .w_full()
                .h(px(50.0))
                .px(px(10.0))
                .rounded(px(25.0))
                .bg(t.bg_surface)
                .border_1()
                .border_color(t.border_subtle)
                .shadow_sm()
                .flex()
                .items_center()
                .gap(px(10.0))
                // Avatar
                .child(
                    div()
                        .id("topbar-avatar")
                        .relative()
                        .w(px(34.0))
                        .h(px(34.0))
                        .flex_shrink_0()
                        .rounded_full()
                        .overflow_hidden()
                        .bg(if is_login {
                            t.accent_blue_soft
                        } else {
                            t.bg_elevated
                        })
                        .border_1()
                        .border_color(if is_login {
                            t.accent_blue
                        } else {
                            t.border_subtle
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_login_modal(cx);
                        }))
                        .child(match avatar_img {
                            Some(av) => img(av)
                                .w_full()
                                .h_full()
                                .rounded_full()
                                .object_fit(ObjectFit::Cover)
                                .into_any_element(),
                            None => div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if is_login {
                                    t.accent_blue
                                } else {
                                    t.text_secondary
                                })
                                .child(initial)
                                .into_any_element(),
                        }),
                )
                // Search capsule (opens Ctrl+K command palette with live search & BV jump)
                .child(
                    div()
                        .id("global-search-bar")
                        .flex_1()
                        .h(px(34.0))
                        .px(px(14.0))
                        .rounded(px(17.0))
                        .bg(t.bg_card)
                        .border_1()
                        .border_color(t.border_subtle)
                        .hover(|s| s.border_color(t.accent_blue.opacity(0.65)))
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
                                        .text_size(px(13.0))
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
                                        .child(if app.search_query.is_empty() {
                                            "搜索视频、UP 主或粘贴 BV 号直达...".to_string()
                                        } else {
                                            app.search_query.clone()
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .px(px(7.0))
                                .py(px(1.5))
                                .rounded(px(6.0))
                                .bg(t.bg_elevated)
                                .font_family(t.font_mono)
                                .text_size(px(10.0))
                                .text_color(t.text_muted)
                                .child("Ctrl+K"),
                        ),
                )
                // Compact Open Local Video button
                .child(
                    div()
                        .id("topbar-open-local")
                        .w(px(32.0))
                        .h(px(32.0))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(t.bg_card)
                        .border_1()
                        .border_color(t.border_subtle)
                        .hover(|s| s.bg(t.bg_card_hover).border_color(t.border_glass))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.0))
                        .text_color(t.text_secondary)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_local_file_dialog(cx);
                        }))
                        .child("📂"),
                )
                // Settings gear button
                .child(
                    div()
                        .id("topbar-settings")
                        .w(px(32.0))
                        .h(px(32.0))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(if app.route == Route::Settings {
                            t.nav_active_bg
                        } else {
                            t.bg_card
                        })
                        .border_1()
                        .border_color(if app.route == Route::Settings {
                            t.accent_blue
                        } else {
                            t.border_subtle
                        })
                        .hover(|s| s.bg(t.bg_card_hover).border_color(t.border_glass))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(14.5))
                        .text_color(if app.route == Route::Settings {
                            t.nav_active_fg
                        } else {
                            t.text_secondary
                        })
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate(Route::Settings, cx);
                        }))
                        .child("⚙"),
                ),
        )
        // Row 2: Centered Floating Segmented Pill Tab Bar
        .when(show_segmented_tabs, |d| {
            d.child(
                div().w_full().flex().justify_center().child(
                    div()
                        .h(px(38.0))
                        .px(px(5.0))
                        .rounded(px(19.0))
                        .bg(t.bg_surface)
                        .border_1()
                        .border_color(t.border_subtle)
                        .shadow_sm()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .children(tabs.into_iter().map(|(route, label)| {
                            let active = app.route == route;
                            div()
                                .id(SharedString::from(format!("seg-tab-{label}")))
                                .h(px(28.0))
                                .px(px(16.0))
                                .rounded(px(14.0))
                                .bg(if active {
                                    t.nav_active_bg
                                } else {
                                    Hsla::transparent_black()
                                })
                                .hover(move |s| {
                                    if active {
                                        s.bg(t.nav_active_bg)
                                    } else {
                                        s.bg(t.bg_card_hover.opacity(0.65))
                                    }
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(12.5))
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(if active {
                                    t.nav_active_fg
                                } else {
                                    t.text_secondary
                                })
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.navigate(route, cx);
                                }))
                                .child(label)
                        })),
                ),
            )
        })
}
