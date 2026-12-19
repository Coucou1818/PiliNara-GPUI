use gpui::prelude::FluentBuilder;
use gpui::*;
use pili_bili::{format_count, DynamicTab, DynamicUpItem};

use crate::components::miuix::{glass_pill, miuix_card};
use crate::state::PiliApp;
use crate::theme::{MiuixTheme, UpPanelPosition};

/// Dedicated Miuix / BiliPai Dynamic Feed Page with configurable UP Selector Panel (Top / Left / Right)
/// and Rich Dynamic Sub-Tabs (All / Video / Draw & Forward / Bangumi).
pub fn render_dynamic_page(
    app: &PiliApp,
    window: &Window,
    cx: &mut Context<PiliApp>,
) -> impl IntoElement {
    let pos = app.dynamic_up_panel_pos;
    let cols_top = app.adaptive_grid_cols(window, false);
    let cols_side = app.adaptive_grid_cols(window, true);

    match pos {
        UpPanelPosition::Top => div()
            .id("dynamic-scroll-top")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .px(px(22.0))
            .pb(px(28.0))
            .pt(px(6.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(render_dynamic_header(app, cx))
            .when(app.user.is_login || !app.dynamic_ups.is_empty(), |d| {
                d.child(render_up_banner_top(app, cx))
            })
            .child(render_dynamic_subtabs(app, cx))
            .child(render_dynamic_feed_body(app, cols_top, cx))
            .into_any_element(),

        UpPanelPosition::Left => div()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .px(px(16.0))
            .pb(px(16.0))
            .pt(px(6.0))
            .flex()
            .gap(px(14.0))
            .child(render_up_sidebar(app, "dynamic-up-rail-left", cx))
            .child(
                div()
                    .id("dynamic-scroll-left-mode")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .pr(px(6.0))
                    .pb(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(render_dynamic_header(app, cx))
                    .child(render_dynamic_subtabs(app, cx))
                    .child(render_dynamic_feed_body(app, cols_side, cx)),
            )
            .into_any_element(),

        UpPanelPosition::Right => div()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .px(px(16.0))
            .pb(px(16.0))
            .pt(px(6.0))
            .flex()
            .gap(px(14.0))
            .child(
                div()
                    .id("dynamic-scroll-right-mode")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .pr(px(6.0))
                    .pb(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(render_dynamic_header(app, cx))
                    .child(render_dynamic_subtabs(app, cx))
                    .child(render_dynamic_feed_body(app, cols_side, cx)),
            )
            .child(render_up_sidebar(app, "dynamic-up-rail-right", cx))
            .into_any_element(),
    }
}

fn render_dynamic_subtabs(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .children(DynamicTab::ALL_TABS.into_iter().map(|tab| {
            let active = app.dynamic_tab == tab;
            div()
                .id(SharedString::from(format!("dyn-subtab-{}", tab.label())))
                .h(px(30.0))
                .px(px(14.0))
                .rounded(px(14.0))
                .bg(if active { t.accent_blue } else { t.bg_card })
                .border_1()
                .border_color(if active {
                    t.accent_blue
                } else {
                    t.border_subtle
                })
                .hover(move |s| {
                    if active {
                        s.bg(t.accent_blue)
                    } else {
                        s.bg(t.bg_card_hover)
                    }
                })
                .flex()
                .items_center()
                .text_size(px(12.0))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active {
                    rgb(0xFFFFFF).into()
                } else {
                    t.text_secondary
                })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_dynamic_tab(tab, cx);
                }))
                .child(tab.label())
        }))
}

fn render_dynamic_header(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let selected_up_name = app.dynamic_selected_mid.and_then(|mid| {
        app.dynamic_ups
            .iter()
            .find(|u| u.mid == mid)
            .map(|u| u.uname.clone())
    });
    let live_count = app.dynamic_ups.iter().filter(|u| u.is_live).count();
    let current_pos = app.dynamic_up_panel_pos;

    miuix_card(t)
        .px(px(18.0))
        .py(px(12.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        // Left: Title + status pills + quick back-to-all chip
        .child(
            div()
                .flex_1()
                .min_w_0()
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
                                .text_size(px(15.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child(match &selected_up_name {
                                    Some(name) => format!("「{name}」的动态投稿"),
                                    None => "关注 UP 主动态".to_string(),
                                }),
                        )
                        .when(live_count > 0, |d| {
                            d.child(
                                div()
                                    .px(px(7.0))
                                    .py(px(2.0))
                                    .rounded(px(7.0))
                                    .bg(t.accent_pink.opacity(0.18))
                                    .border_1()
                                    .border_color(t.accent_pink.opacity(0.5))
                                    .font_family(t.font_mono)
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.accent_pink)
                                    .child(format!("● {live_count} 位直播中")),
                            )
                        })
                        .when(selected_up_name.is_some(), |d| {
                            d.child(
                                div()
                                    .id("btn-dynamic-all")
                                    .px(px(9.0))
                                    .py(px(2.0))
                                    .rounded(px(8.0))
                                    .bg(t.accent_blue_soft)
                                    .border_1()
                                    .border_color(t.accent_blue)
                                    .hover(|s| s.bg(t.accent_blue).text_color(rgb(0xFFFFFF)))
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.accent_blue)
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.select_dynamic_up(None, cx);
                                    }))
                                    .child("← 全部关注"),
                            )
                        }),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(t.text_secondary)
                        .child(if app.user.is_login {
                            format!(
                                "已加载 {} 位关注 UP 主 · 点击头像筛选投稿，点击粉色 LIVE 标签直达直播间",
                                app.dynamic_ups.len()
                            )
                        } else {
                            "当前未登录，点击右侧按钮扫码登录即可解锁专属关注 UP 栏与动态时间线"
                                .to_string()
                        }),
                ),
        )
        // Right: Quick 3-position Miuix segmented switch (Top / Left / Right) + Refresh / Login
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .p(px(3.0))
                        .rounded(px(11.0))
                        .bg(t.bg_elevated)
                        .border_1()
                        .border_color(t.border_subtle)
                        .flex()
                        .items_center()
                        .gap(px(2.0))
                        .children(UpPanelPosition::ALL.into_iter().map(|pos| {
                            let active = pos == current_pos;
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
                            div()
                                .id(SharedString::from(format!("dyn-pos-{}", pos.short_label())))
                                .h(px(26.0))
                                .px(px(10.0))
                                .rounded(px(8.0))
                                .bg(bg)
                                .hover(move |s| {
                                    if active {
                                        s.bg(t.accent_blue)
                                    } else {
                                        s.bg(t.bg_card_hover)
                                    }
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(11.5))
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(fg)
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_dynamic_up_panel_pos(pos, cx);
                                }))
                                .child(pos.short_label())
                        })),
                )
                .child(
                    div()
                        .id("btn-dynamic-refresh")
                        .h(px(32.0))
                        .px(px(13.0))
                        .rounded(px(10.0))
                        .bg(t.accent_blue)
                        .hover(|s| s.opacity(0.9))
                        .flex()
                        .items_center()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(0xFFFFFF))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.user.is_login {
                                this.load_dynamic_feed(true, cx);
                                if this.dynamic_tab != DynamicTab::Video {
                                    this.load_dynamic_rich(false, cx);
                                }
                            } else {
                                this.open_login_modal(cx);
                            }
                        }))
                        .child(if !app.user.is_login {
                            "🔑 扫码登录"
                        } else if app.dynamic_loading {
                            "↻ 同步中..."
                        } else {
                            "↻ 刷新动态"
                        }),
                ),
        )
}

/// Top horizontal scrollable followed UP banner (Miuix rounded surface card).
fn render_up_banner_top(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let all_active = app.dynamic_selected_mid.is_none();

    miuix_card(t)
        .w_full()
        .px(px(12.0))
        .py(px(10.0))
        .child(
            div()
                .id("dynamic-up-strip-top")
                .w_full()
                .overflow_x_scroll()
                .flex()
                .items_center()
                .gap(px(8.0))
                // "全部" chip
                .child(render_all_up_item(all_active, true, t, cx))
                // Followed UPs
                .children(app.dynamic_ups.iter().enumerate().map(|(idx, up)| {
                    let active = app.dynamic_selected_mid == Some(up.mid);
                    render_up_item(idx, up, active, true, app, cx)
                })),
        )
}

/// Compact Left or Right vertical scrollable followed UP dock panel (78px compact Miuix / BiliPai width).
fn render_up_sidebar(
    app: &PiliApp,
    scroll_id: &'static str,
    cx: &mut Context<PiliApp>,
) -> impl IntoElement {
    let t = &app.theme;
    let all_active = app.dynamic_selected_mid.is_none();

    div()
        .w(px(78.0))
        .flex_shrink_0()
        .h_full()
        .rounded(px(16.0))
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border_subtle)
        .p(px(6.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .px(px(4.0))
                .pt(px(2.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child("关注"),
                )
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_size(px(10.0))
                        .text_color(t.text_muted)
                        .child(format!("{}", app.dynamic_ups.len())),
                ),
        )
        .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
        .child(
            div()
                .id(scroll_id)
                .flex_1()
                .w_full()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(render_all_up_item(all_active, false, t, cx))
                .children(app.dynamic_ups.iter().enumerate().map(|(idx, up)| {
                    let active = app.dynamic_selected_mid == Some(up.mid);
                    render_up_item(idx, up, active, false, app, cx)
                })),
        )
}

fn render_all_up_item(
    active: bool,
    horizontal: bool,
    t: &MiuixTheme,
    cx: &mut Context<PiliApp>,
) -> impl IntoElement {
    let bg = if active {
        t.nav_active_bg
    } else {
        Hsla::transparent_black()
    };
    let av_size = if horizontal { 40.0 } else { 38.0 };

    div()
        .id(if horizontal {
            "dyn-up-all-top"
        } else {
            "dyn-up-all-side"
        })
        .when(horizontal, |d| d.w(px(68.0)).flex_shrink_0())
        .when(!horizontal, |d| d.w_full())
        .py(px(6.0))
        .px(px(3.0))
        .rounded(px(16.0))
        .bg(bg)
        .hover(|s| s.bg(t.bg_card_hover))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(5.0))
        .cursor_pointer()
        .on_click(cx.listener(|this, _, _, cx| {
            this.select_dynamic_up(None, cx);
        }))
        .child(
            div()
                .w(px(av_size))
                .h(px(av_size))
                .rounded_full()
                .bg(t.accent_blue)
                .border_2()
                .border_color(if active {
                    t.accent_blue
                } else {
                    Hsla::transparent_black()
                })
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(14.5))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(0xFFFFFF))
                .child("全"),
        )
        .child(
            div()
                .whitespace_nowrap()
                .text_size(px(10.5))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active {
                    t.accent_blue
                } else {
                    t.text_secondary
                })
                .child("全部"),
        )
}

fn render_up_item(
    idx: usize,
    up: &DynamicUpItem,
    active: bool,
    horizontal: bool,
    app: &PiliApp,
    cx: &mut Context<PiliApp>,
) -> impl IntoElement {
    let t = &app.theme;
    let mid = up.mid;
    let avatar = app.resolve_avatar(&up.face);
    let short_name = truncate_chars(&up.uname, if horizontal { 5 } else { 4 });
    let initial = up.uname.chars().next().unwrap_or('U').to_string();
    let is_live = up.is_live;
    let has_update = up.has_update;
    let live_up_clone = up.clone();
    let av_size = if horizontal { 40.0 } else { 38.0 };

    let bg = if active {
        t.nav_active_bg
    } else {
        Hsla::transparent_black()
    };
    let ring_col = if active {
        t.accent_blue
    } else if is_live {
        t.accent_pink
    } else {
        Hsla::transparent_black()
    };

    div()
        .id(SharedString::from(format!(
            "dyn-up-{}-{idx}-{mid}",
            if horizontal { "h" } else { "v" }
        )))
        .when(horizontal, |d| d.w(px(68.0)).flex_shrink_0())
        .when(!horizontal, |d| d.w_full())
        .py(px(6.0))
        .px(px(3.0))
        .rounded(px(16.0))
        .bg(bg)
        .hover(|s| s.bg(t.bg_card_hover))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(5.0))
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select_dynamic_up(Some(mid), cx);
        }))
        // Circular anti-aliased avatar + unread red dot + live badge
        .child(
            div()
                .relative()
                .w(px(av_size))
                .h(px(av_size))
                .child(
                    div()
                        .w(px(av_size))
                        .h(px(av_size))
                        .rounded_full()
                        .overflow_hidden()
                        .bg(t.bg_elevated)
                        .border_2()
                        .border_color(ring_col)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(if let Some(img_handle) = avatar {
                            img(img_handle)
                                .w_full()
                                .h_full()
                                .rounded_full()
                                .object_fit(ObjectFit::Cover)
                                .into_any_element()
                        } else {
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(t.text_secondary)
                                .child(initial)
                                .into_any_element()
                        }),
                )
                // Unread update dot
                .when(has_update && !is_live, |d| {
                    d.child(
                        div()
                            .absolute()
                            .top(px(0.0))
                            .right(px(0.0))
                            .w(px(9.0))
                            .h(px(9.0))
                            .rounded_full()
                            .bg(t.accent_pink)
                            .border_2()
                            .border_color(t.bg_surface),
                    )
                })
                // Clickable pink LIVE badge -> jumps directly to live room
                .when(is_live, |d| {
                    d.child(
                        div()
                            .id(SharedString::from(format!("dyn-live-jump-{mid}")))
                            .absolute()
                            .bottom(px(-3.0))
                            .left(px(3.0))
                            .right(px(3.0))
                            .h(px(14.0))
                            .rounded(px(7.0))
                            .bg(t.accent_pink)
                            .hover(|s| s.opacity(0.9))
                            .flex()
                            .items_center()
                            .justify_center()
                            .font_family(t.font_mono)
                            .text_size(px(8.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xFFFFFF))
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.open_dynamic_live_up(live_up_clone.clone(), cx);
                            }))
                            .child("LIVE"),
                    )
                }),
        )
        // Truncated UP name
        .child(
            div()
                .whitespace_nowrap()
                .text_size(px(10.5))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active {
                    t.accent_blue
                } else {
                    t.text_secondary
                })
                .child(short_name),
        )
}

fn render_dynamic_feed_body(
    app: &PiliApp,
    cols: u16,
    cx: &mut Context<PiliApp>,
) -> impl IntoElement {
    let t = &app.theme;

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        // Error or login prompt card
        .when_some(app.dynamic_error.clone(), |d, err| {
            d.child(
                miuix_card(t)
                    .px(px(16.0))
                    .py(px(12.0))
                    .border_color(rgba(0xE11D4866))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgb(0xFB7185))
                            .child(err),
                    )
                    .child(
                        div()
                            .id("btn-retry-dynamic")
                            .px(px(12.0))
                            .py(px(5.0))
                            .rounded(px(9.0))
                            .bg(t.accent_blue)
                            .text_size(px(12.0))
                            .text_color(rgb(0xFFFFFF))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.user.is_login {
                                    this.load_dynamic_feed(true, cx);
                                    if this.dynamic_tab != DynamicTab::Video {
                                        this.load_dynamic_rich(false, cx);
                                    }
                                } else {
                                    this.open_login_modal(cx);
                                }
                            }))
                            .child(if app.user.is_login { "重试" } else { "去扫码登录" }),
                    ),
            )
        })
        // Responsive Video Card Grid on Video Tab, or Rich Dynamic Stream on All / Draw / Bangumi!
        .when(app.dynamic_tab != DynamicTab::Video && !app.dynamic_rich_items.is_empty(), |d| {
            d.child(render_rich_dynamic_list(app, cx))
        })
        .when(app.dynamic_tab == DynamicTab::Video && !app.dynamic_cards.is_empty(), |d| {
            d.child(
                div()
                    .w_full()
                    .grid()
                    .grid_cols(cols)
                    .gap(px(16.0))
                    .children(app.dynamic_cards.iter().enumerate().map(|(idx, card)| {
                        let cover = app.resolve_cover(card);
                        let alpha = app.cover_alpha(&card.cover_url);
                        let bvid = card.bvid.clone();
                        let bvid_ctx = card.bvid.clone();
                        let aid = card.aid;
                        let cid = card.cid;
                        let title = card.title.clone();
                        let title_ctx = card.title.clone();
                        let up_name = card.up_name.clone();
                        let up_ctx = card.up_name.clone();
                        let up_mid = card.up_mid;
                        let views_text = card.views_text.clone();
                        let date_text = card.date_text.clone();
                        let duration_text = card.duration_text.clone();
                        let badge = card.badge.clone();

                        miuix_card(t)
                            .id(SharedString::from(format!("dyn-video-card-{idx}")))
                            .p(px(10.0))
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(t.bg_card_hover).border_color(t.border_glass))
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.open_card_context_menu(
                                        ev.position.x.into(),
                                        ev.position.y.into(),
                                        bvid_ctx.clone(),
                                        aid,
                                        cid,
                                        title_ctx.clone(),
                                        up_ctx.clone(),
                                        up_mid,
                                        cx,
                                    );
                                }),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !bvid.is_empty() {
                                    this.open_bili_video_fast(bvid.clone(), cid, cx);
                                }
                            }))
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .h(px(176.0))
                                    .rounded(px(12.0))
                                    .overflow_hidden()
                                    .bg(t.bg_elevated)
                                    .child(
                                        img(cover)
                                            .w_full()
                                            .h_full()
                                            .opacity(alpha)
                                            .object_fit(ObjectFit::Cover),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .left(px(8.0))
                                            .bottom(px(8.0))
                                            .child(glass_pill(duration_text, t, true)),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .right(px(8.0))
                                            .bottom(px(8.0))
                                            .child(glass_pill(badge, t, true)),
                                    ),
                            )
                            .child(
                                div()
                                    .px(px(2.0))
                                    .h(px(40.0))
                                    .overflow_hidden()
                                    .text_size(px(13.5))
                                    .line_height(px(20.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .px(px(2.0))
                                    .pb(px(2.0))
                                    .overflow_hidden()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .text_size(px(11.5))
                                    .text_color(t.text_muted)
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("dyn-up-link-{idx}")))
                                            .hover(|s| s.text_color(t.accent_blue))
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation()
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                if up_mid > 0 {
                                                    this.open_up_space(up_mid, cx);
                                                }
                                            }))
                                            .child(up_name),
                                    )
                                    .child("·")
                                    .child(views_text)
                                    .child("·")
                                    .child(date_text),
                            )
                    })),
            )
        })
        // Load more pagination pill
        .when(app.dynamic_offset.is_some(), |d| {
            d.child(
                div()
                    .w_full()
                    .pt(px(4.0))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .id("btn-dynamic-load-more")
                            .h(px(38.0))
                            .px(px(24.0))
                            .rounded(px(14.0))
                            .bg(t.bg_card)
                            .border_1()
                            .border_color(t.border_subtle)
                            .hover(|s| s.bg(t.bg_card_hover).border_color(t.accent_blue))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text_primary)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.dynamic_tab == DynamicTab::Video {
                                    this.load_more_dynamic(cx);
                                } else {
                                    this.load_dynamic_rich(true, cx);
                                }
                            }))
                            .child(if app.dynamic_loading_more {
                                "↻ 正在加载更多动态..."
                            } else {
                                "加载更多动态 ↓"
                            }),
                    ),
            )
        })
}

fn render_rich_dynamic_list(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    div()
        .w_full()
        .grid()
        .grid_cols(2)
        .gap(px(16.0))
        .children(app.dynamic_rich_items.iter().enumerate().map(|(idx, item)| {
            let av = app.resolve_avatar(&item.author_face);
            let author_initial = item.author_name.chars().next().unwrap_or('U').to_string();
            let mid = item.author_mid;
            let has_media = item.video.is_some() || !item.images.is_empty();
            let caption_text = item.text.trim().to_string();
            let video_title_dup = item
                .video
                .as_ref()
                .map(|v| v.title.trim() == caption_text)
                .unwrap_or(false);

            miuix_card(t)
                .id(SharedString::from(format!("dyn-rich-{idx}")))
                .p(px(14.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                // 1. Author header (circular masked avatar + name + pub time + stats)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id(SharedString::from(format!("dyn-rich-author-{idx}")))
                                .flex()
                                .items_center()
                                .gap(px(9.0))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if mid > 0 {
                                        this.open_up_space(mid, cx);
                                    }
                                }))
                                .child(
                                    div()
                                        .w(px(34.0))
                                        .h(px(34.0))
                                        .rounded_full()
                                        .overflow_hidden()
                                        .bg(t.bg_elevated)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(match av {
                                            Some(h) => img(h)
                                                .w_full()
                                                .h_full()
                                                .rounded_full()
                                                .object_fit(ObjectFit::Cover)
                                                .into_any_element(),
                                            None => div()
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(t.text_secondary)
                                                .child(author_initial)
                                                .into_any_element(),
                                        }),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(t.text_primary)
                                                .child(item.author_name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(t.text_muted)
                                                .child(item.pub_time.clone()),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .font_family(t.font_mono)
                                .text_size(px(10.5))
                                .text_color(t.text_muted)
                                .child(format!(
                                    "👍 {}  💬 {}",
                                    format_count(item.likes),
                                    format_count(item.comments)
                                )),
                        ),
                )
                // 2. LARGE Full-Width Embedded Video / Bangumi Cover + Title at Bottom!
                .when_some(item.video.clone(), |d, v| {
                    let cov = app.cover_cache.get(&v.cover_url).cloned();
                    let bvid = v.bvid.clone();
                    let season_id = v.cid;
                    let badge_txt = v.badge.clone();
                    let views_txt = format!("{}播放", format_count(v.views));
                    let title_txt = v.title.clone();
                    d.child(
                        div()
                            .id(SharedString::from(format!("dyn-rich-vid-{idx}")))
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(9.0))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !bvid.is_empty() {
                                    this.open_bili_video_fast(bvid.clone(), 0, cx);
                                } else if season_id > 0 {
                                    this.open_bangumi_detail(season_id, cx);
                                }
                            }))
                            // Enlarged 16:9 hero cover
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .h(px(210.0))
                                    .rounded(px(12.0))
                                    .overflow_hidden()
                                    .bg(t.bg_elevated)
                                    .when_some(cov, |el, h| {
                                        el.child(
                                            img(h).w_full().h_full().object_fit(ObjectFit::Cover),
                                        )
                                    })
                                    .child(
                                        div()
                                            .absolute()
                                            .left(px(8.0))
                                            .bottom(px(8.0))
                                            .child(glass_pill(badge_txt, t, true)),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .right(px(8.0))
                                            .bottom(px(8.0))
                                            .child(glass_pill(views_txt, t, true)),
                                    ),
                            )
                            // Prominent title placed cleanly at the bottom below the cover
                            .child(
                                div()
                                    .px(px(2.0))
                                    .text_size(px(14.0))
                                    .line_height(px(20.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(title_txt),
                            ),
                    )
                })
                // 3. LARGE Draw / Opus Image Showcase (full-width hero for 1 image, 2-col large grid for multiple)
                .when(!item.images.is_empty(), |d| {
                    if item.images.len() == 1 {
                        let u = &item.images[0];
                        let url = u.clone();
                        let img_h = app.cover_cache.get(u).cloned();
                        d.child(
                            div()
                                .id(SharedString::from(format!("dyn-img-{idx}-0")))
                                .w_full()
                                .h(px(220.0))
                                .rounded(px(12.0))
                                .overflow_hidden()
                                .bg(t.bg_elevated)
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_lightbox(url.clone(), cx);
                                }))
                                .when_some(img_h, |el, h| {
                                    el.child(img(h).w_full().h_full().object_fit(ObjectFit::Cover))
                                }),
                        )
                    } else {
                        d.child(
                            div()
                                .w_full()
                                .grid()
                                .grid_cols(2)
                                .gap(px(8.0))
                                .children(item.images.iter().take(4).enumerate().map(|(pi, u)| {
                                    let url = u.clone();
                                    let img_h = app.cover_cache.get(u).cloned();
                                    div()
                                        .id(SharedString::from(format!("dyn-img-{idx}-{pi}")))
                                        .w_full()
                                        .h(px(144.0))
                                        .rounded(px(10.0))
                                        .overflow_hidden()
                                        .bg(t.bg_elevated)
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_lightbox(url.clone(), cx);
                                        }))
                                        .when_some(img_h, |el, h| {
                                            el.child(
                                                img(h)
                                                    .w_full()
                                                    .h_full()
                                                    .object_fit(ObjectFit::Cover),
                                            )
                                        })
                                })),
                        )
                    }
                })
                // 4. Title / Caption placed cleanly at the BOTTOM below the cover/images!
                .when(!caption_text.is_empty() && !video_title_dup, |d| {
                    d.child(
                        div()
                            .px(px(2.0))
                            .text_size(if has_media && item.video.is_none() {
                                px(13.5)
                            } else {
                                px(12.5)
                            })
                            .line_height(px(19.5))
                            .font_weight(if has_media && item.video.is_none() {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if has_media && item.video.is_none() {
                                t.text_primary
                            } else {
                                t.text_secondary
                            })
                            .child(caption_text),
                    )
                })
                // 5. Nested Forwarded Original Dynamic
                .when(item.orig_author.is_some() || item.orig_text.is_some(), |d| {
                    let orig_v = item.orig_video.clone();
                    d.child(
                        div()
                            .p(px(10.0))
                            .rounded(px(12.0))
                            .bg(t.bg_elevated)
                            .border_1()
                            .border_color(t.border_subtle)
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .when_some(item.orig_author.clone(), |el, oa| {
                                el.child(
                                    div()
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(t.accent_blue)
                                        .child(format!("转发自 @{oa}")),
                                )
                            })
                            .when_some(orig_v, |el, ov| {
                                let bv = ov.bvid.clone();
                                let orig_cov = app.cover_cache.get(&ov.cover_url).cloned();
                                el.child(
                                    div()
                                        .id(SharedString::from(format!("dyn-orig-v-{idx}")))
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.0))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if !bv.is_empty() {
                                                this.open_bili_video_fast(bv.clone(), 0, cx);
                                            }
                                        }))
                                        .when_some(orig_cov, |vc, h| {
                                            vc.child(
                                                div()
                                                    .w_full()
                                                    .h(px(164.0))
                                                    .rounded(px(10.0))
                                                    .overflow_hidden()
                                                    .bg(t.bg_card)
                                                    .child(
                                                        img(h)
                                                            .w_full()
                                                            .h_full()
                                                            .object_fit(ObjectFit::Cover),
                                                    ),
                                            )
                                        })
                                        .child(
                                            div()
                                                .px(px(4.0))
                                                .text_size(px(12.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(t.text_primary)
                                                .child(format!("▶ {}", ov.title)),
                                        ),
                                )
                            })
                            .when_some(item.orig_text.clone(), |el, ot| {
                                el.child(
                                    div()
                                        .text_size(px(12.0))
                                        .line_height(px(18.0))
                                        .text_color(t.text_secondary)
                                        .child(ot),
                                )
                            }),
                    )
                })
        }))
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let taken: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{taken}…")
    } else {
        taken
    }
}
