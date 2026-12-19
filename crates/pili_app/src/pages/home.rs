use gpui::prelude::FluentBuilder;
use gpui::*;
use pili_bili::format_count;

use crate::components::miuix::{glass_pill, miuix_card};
use crate::covers::generate_cover;
use crate::state::{FeedSource, PiliApp, Route};

/// Home / Popular / Weekly / Search / Bangumi Feed Page (Liquid Glass 2.0 + BiliPai calm card hierarchy).
pub fn render_home_page(
    app: &PiliApp,
    window: &Window,
    cx: &mut Context<PiliApp>,
) -> impl IntoElement {
    let t = &app.theme;
    let cols = app.adaptive_grid_cols(window, false);
    let categories = [
        "全部", "科技", "动画", "音乐", "游戏", "影视", "生活", "数码", "鬼畜",
    ];
    let selected_cat = app.selected_category;

    let search_banner = match &app.feed_source {
        FeedSource::Search(q) if app.route == Route::Home => Some(q.clone()),
        _ => None,
    };

    let show_login_banner =
        app.route == Route::Home && !app.user.is_login && !app.dismiss_login_banner && search_banner.is_none();

    let route_banner: Option<(&str, &str)> = match app.route {
        Route::Popular => Some((
            "综合热门榜单",
            "实时同步 B 站全站综合热门视频，点击任意卡片即刻播放",
        )),
        Route::Weekly => Some((
            "每周必看精选",
            "B 站每周编辑精选高质量投稿，支持切换往期榜单",
        )),
        Route::Bangumi => Some((
            "番剧与国创热播榜",
            "实时同步 B 站近三日热门番剧排行，点击海报直接打开正片选集与追番",
        )),
        _ => None,
    };

    div()
        .id("home-scroll")
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_y_scroll()
        .px(px(18.0))
        .pb(px(28.0))
        .pt(px(6.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        // Dismissible BiliPai-style login tip banner
        .when(show_login_banner, |d| {
            d.child(
                div()
                    .w_full()
                    .h(px(40.0))
                    .px(px(16.0))
                    .rounded(px(14.0))
                    .bg(t.bg_surface)
                    .border_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(t.text_secondary)
                            .child("登录解锁个性化推荐、动态订阅与 1080P60 / 4K 高画质"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .id("home-login-go")
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.accent_blue)
                                    .hover(|s| s.opacity(0.8))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_login_modal(cx);
                                    }))
                                    .child("去登录"),
                            )
                            .child(
                                div()
                                    .id("home-login-dismiss")
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .rounded_full()
                                    .hover(|s| s.bg(t.bg_card_hover))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(13.0))
                                    .text_color(t.text_muted)
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.dismiss_login_banner = true;
                                        this.save_settings();
                                        cx.notify();
                                    }))
                                    .child("×"),
                            ),
                    ),
            )
        })
        // Active Search Banner
        .when_some(search_banner, |d, q| {
            d.child(
                miuix_card(t)
                    .px(px(16.0))
                    .py(px(10.0))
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
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(format!("🔍 搜索结果：「{q}」")),
                            )
                            .child(
                                div()
                                    .font_family(t.font_mono)
                                    .text_size(px(11.5))
                                    .text_color(t.text_muted)
                                    .child(format!("共 {} 条", app.cards.len())),
                            ),
                    )
                    .child(
                        div()
                            .id("btn-back-rcmd")
                            .px(px(12.0))
                            .py(px(5.0))
                            .rounded(px(10.0))
                            .bg(t.bg_elevated)
                            .hover(|s| s.bg(t.bg_card_hover))
                            .text_size(px(12.0))
                            .text_color(t.text_primary)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.selected_category = "全部";
                                this.search_query.clear();
                                this.load_home_feed(false, cx);
                            }))
                            .child("← 返回推荐"),
                    ),
            )
        })
        // Secondary Route Banner (Popular / Weekly / Bangumi)
        .when_some(route_banner, |d, (title, desc)| {
            d.child(
                miuix_card(t)
                    .px(px(16.0))
                    .py(px(11.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(t.text_secondary)
                                    .child(desc),
                            ),
                    )
                    .child(
                        div()
                            .id("banner-action")
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(10.0))
                            .bg(t.nav_active_bg)
                            .hover(|s| s.opacity(0.85))
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.nav_active_fg)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| match this.route {
                                Route::Popular => this.load_popular_feed(true, cx),
                                Route::Weekly => this.load_weekly_list(true, cx),
                                Route::Bangumi => this.load_bangumi_ranking(cx),
                                _ => this.open_local_file_dialog(cx),
                            }))
                            .child(match app.route {
                                Route::Popular => "下一页热门",
                                Route::Weekly => "↻ 刷新期数",
                                Route::Bangumi => "↻ 刷新番剧榜",
                                _ => "打开本地视频",
                            }),
                    ),
            )
        })
        // Weekly Series Number Selector Strip
        .when(app.route == Route::Weekly && !app.weekly_series.is_empty(), |d| {
            d.child(
                div()
                    .id("weekly-strip")
                    .w_full()
                    .overflow_x_scroll()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .children(app.weekly_series.iter().take(18).map(|s| {
                        let num = s.number;
                        let active = app.selected_weekly_num == num;
                        div()
                            .id(SharedString::from(format!("wk-{num}")))
                            .flex_shrink_0()
                            .h(px(30.0))
                            .px(px(12.0))
                            .rounded(px(12.0))
                            .bg(if active { t.nav_active_bg } else { t.bg_surface })
                            .border_1()
                            .border_color(if active {
                                t.accent_blue.opacity(0.6)
                            } else {
                                t.border_subtle
                            })
                            .hover(|st| st.bg(t.bg_card_hover))
                            .flex()
                            .items_center()
                            .text_size(px(11.5))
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
                                this.load_weekly_issue(num, cx);
                            }))
                            .child(format!("第{num}期"))
                    })),
            )
        })
        // Subtle category filter chips + refresh button (only on Home / Popular)
        .when(matches!(app.route, Route::Home | Route::Popular), |d| {
            d.child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.0))
                            .children(categories.into_iter().map(|cat| {
                                let active = cat == selected_cat;
                                div()
                                    .id(SharedString::from(format!("cat-{cat}")))
                                    .h(px(28.0))
                                    .px(px(12.0))
                                    .rounded(px(14.0))
                                    .bg(if active {
                                        t.nav_active_bg
                                    } else {
                                        t.bg_surface
                                    })
                                    .border_1()
                                    .border_color(if active {
                                        t.accent_blue.opacity(0.45)
                                    } else {
                                        t.border_subtle
                                    })
                                    .hover(|s| s.bg(t.bg_card_hover))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(12.0))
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
                                        this.selected_category = cat;
                                        if cat == "全部" {
                                            this.load_home_feed(false, cx);
                                        } else {
                                            this.submit_search(cat.to_string(), cx);
                                            this.selected_category = cat;
                                        }
                                    }))
                                    .child(cat)
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("btn-refresh-feed")
                                    .h(px(28.0))
                                    .px(px(11.0))
                                    .rounded(px(10.0))
                                    .bg(t.bg_surface)
                                    .border_1()
                                    .border_color(t.border_subtle)
                                    .hover(|s| s.bg(t.bg_card_hover))
                                    .flex()
                                    .items_center()
                                    .text_size(px(12.0))
                                    .text_color(t.text_secondary)
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.route == Route::Popular {
                                            this.load_popular_feed(true, cx);
                                        } else {
                                            this.selected_category = "全部";
                                            this.load_home_feed(true, cx);
                                        }
                                    }))
                                    .child(if app.feed_loading {
                                        "↻ 加载中..."
                                    } else {
                                        "↻ 换一批"
                                    }),
                            )
                            .child(
                                div()
                                    .id("sort-toggle")
                                    .h(px(28.0))
                                    .px(px(10.0))
                                    .rounded(px(10.0))
                                    .bg(t.bg_surface)
                                    .border_1()
                                    .border_color(t.border_subtle)
                                    .hover(|s| s.bg(t.bg_card_hover))
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .text_size(px(11.5))
                                    .text_color(t.text_secondary)
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cycle_home_sort(cx);
                                    }))
                                    .child(app.sort_mode),
                            ),
                    ),
            )
        })
        // Error notice
        .when_some(app.feed_error.clone(), |d, err| {
            d.child(
                miuix_card(t)
                    .px(px(16.0))
                    .py(px(10.0))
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
                            .id("btn-retry-feed")
                            .px(px(12.0))
                            .py(px(5.0))
                            .rounded(px(9.0))
                            .bg(t.accent_blue)
                            .text_size(px(12.0))
                            .text_color(rgb(0xFFFFFF))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.load_home_feed(false, cx);
                            }))
                            .child("重试"),
                    ),
            )
        })
        // Bangumi 5-column Portrait Poster Grid
        .when(app.route == Route::Bangumi, |d| {
            d.child(
                div()
                    .w_full()
                    .grid()
                    .grid_cols(5)
                    .gap(px(16.0))
                    .children(app.bangumi_items.iter().enumerate().map(|(idx, item)| {
                        let cover = app
                            .cover_cache
                            .get(&item.cover)
                            .cloned()
                            .unwrap_or_else(|| generate_cover(idx % 8, 240, 320));
                        let alpha = app.cover_alpha(&item.cover);
                        let season_id = item.season_id;
                        miuix_card(t)
                            .id(SharedString::from(format!("bangumi-card-{idx}")))
                            .p(px(9.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(t.bg_card_hover).border_color(t.border_glass))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_bangumi_detail(season_id, cx);
                            }))
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .h(px(230.0))
                                    .rounded(px(13.0))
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
                                            .top(px(8.0))
                                            .left(px(8.0))
                                            .px(px(7.0))
                                            .py(px(2.0))
                                            .rounded(px(7.0))
                                            .bg(t.accent_blue)
                                            .font_family(t.font_mono)
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(0xFFFFFF))
                                            .child(format!("#{}", idx + 1)),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .left(px(8.0))
                                            .bottom(px(8.0))
                                            .child(glass_pill(item.new_ep_desc.clone(), t, false)),
                                    ),
                            )
                            .child(
                                div()
                                    .px(px(2.0))
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(item.title.clone()),
                            )
                            .child(
                                div()
                                    .px(px(2.0))
                                    .text_size(px(11.0))
                                    .text_color(t.text_muted)
                                    .child(format!(
                                        "{}播放 · 评分 {}",
                                        format_count(item.views),
                                        item.rating
                                    )),
                            )
                    })),
            )
        })
        // Calm, BiliPai-inspired Video Card Grid (Clean cover, 2-line title, UP line, icon stats, explicit ⋮ button)
        .when(app.route != Route::Bangumi, |d| {
            d.child(
                div()
                    .w_full()
                    .grid()
                    .grid_cols(cols)
                    .gap(px(16.0))
                    .children(app.cards.iter().enumerate().map(|(idx, card)| {
                        let cover = app.resolve_cover(card);
                        let alpha = app.cover_alpha(&card.cover_url);
                        let bvid_ctx = card.bvid.clone();
                        let bvid_menu = card.bvid.clone();
                        let aid = card.aid;
                        let cid = card.cid;
                        let title = card.title.clone();
                        let title_ctx = card.title.clone();
                        let title_menu = card.title.clone();
                        let up_name = card.up_name.clone();
                        let up_ctx = card.up_name.clone();
                        let up_menu = card.up_name.clone();
                        let up_mid = card.up_mid;
                        let views_text = card.views_text.clone();
                        let danmaku_text = card.danmaku_text.clone();
                        let date_text = card.date_text.clone();
                        let duration_text = card.duration_text.clone();

                        miuix_card(t)
                            .id(SharedString::from(format!("video-card-{idx}")))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .p(px(9.0))
                            .hover(|s| s.bg(t.bg_card_hover).border_color(t.border_glass))
                            .cursor_pointer()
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
                                this.open_video_card(idx, cx);
                            }))
                            // Clean Miuix rounded thumbnail with subtle bottom-right duration pill
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .h(px(164.0))
                                    .rounded(px(11.0))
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
                                            .right(px(7.0))
                                            .bottom(px(7.0))
                                            .child(glass_pill(duration_text.clone(), t, true)),
                                    ),
                            )
                            // 2-line title
                            .child(
                                div()
                                    .px(px(2.0))
                                    .h(px(38.0))
                                    .overflow_hidden()
                                    .text_size(px(13.5))
                                    .line_height(px(19.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.text_primary)
                                    .child(title),
                            )
                            // Standalone UP creator line
                            .child(
                                div()
                                    .id(SharedString::from(format!("home-up-{idx}")))
                                    .px(px(2.0))
                                    .text_size(px(11.5))
                                    .text_color(t.text_secondary)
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
                            // Bottom stats + publish/duration + explicit ⋮ menu button
                            .child(
                                div()
                                    .px(px(2.0))
                                    .flex()
                                    .items_end()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(10.0))
                                                    .text_size(px(11.0))
                                                    .text_color(t.text_muted)
                                                    .child(format!("▶ {views_text}"))
                                                    .child(format!("▤ {danmaku_text}")),
                                            )
                                            .child(
                                                div()
                                                    .font_family(t.font_mono)
                                                    .text_size(px(10.5))
                                                    .text_color(t.text_muted)
                                                    .child(format!("{date_text} · {duration_text}")),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("card-more-{idx}")))
                                            .w(px(24.0))
                                            .h(px(24.0))
                                            .rounded(px(7.0))
                                            .hover(|s| s.bg(t.bg_card_hover).text_color(t.text_primary))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(14.0))
                                            .text_color(t.text_muted)
                                            .cursor_pointer()
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation()
                                            })
                                            .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                                                cx.stop_propagation();
                                                this.open_card_context_menu(
                                                    ev.position().x.into(),
                                                    ev.position().y.into(),
                                                    bvid_menu.clone(),
                                                    aid,
                                                    cid,
                                                    title_menu.clone(),
                                                    up_menu.clone(),
                                                    up_mid,
                                                    cx,
                                                );
                                            }))
                                            .child("⋮"),
                                    ),
                            )
                    })),
            )
        })
}
