use gpui::prelude::FluentBuilder;
use gpui::*;
use pili_bili::format_count;

use crate::components::miuix::{glass_pill, miuix_card};
use crate::covers::generate_cover;
use crate::state::{FeedSource, PiliApp, Route};

/// Home / Popular / Search / Bangumi Feed Page (Adaptive Columns + 180ms Fade-in + Right-Click Context Menu + Direct PGC Bangumi).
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
        FeedSource::Search(q) => Some(q.clone()),
        _ => None,
    };

    let route_banner: Option<(&str, &str)> = match app.route {
        Route::Popular => Some((
            "综合热门榜单",
            "实时同步 B 站全站综合热门视频，点击任意卡片即刻加速播放",
        )),
        Route::Bangumi => Some((
            "番剧与国创热播榜",
            "实时同步 B 站近三日热门番剧排行，点击任意海报直接打开正片选集与追番",
        )),
        _ => None,
    };

    div()
        .id("home-scroll")
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_y_scroll()
        .px(px(22.0))
        .pb(px(28.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        // Active Search Banner
        .when_some(search_banner, |d, q| {
            d.child(
                miuix_card(t)
                    .px(px(16.0))
                    .py(px(11.0))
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
                            .py(px(6.0))
                            .rounded(px(10.0))
                            .bg(t.bg_elevated)
                            .border_1()
                            .border_color(t.border_subtle)
                            .hover(|s| s.bg(t.bg_card_hover))
                            .text_size(px(12.0))
                            .text_color(t.text_primary)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.selected_category = "全部";
                                this.search_query.clear();
                                this.load_home_feed(false, cx);
                            }))
                            .child("← 返回首页推荐"),
                    ),
            )
        })
        // Optional subtle banner on secondary rail tabs
        .when_some(route_banner, |d, (title, desc)| {
            d.child(
                miuix_card(t)
                    .px(px(18.0))
                    .py(px(12.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(t.text_secondary)
                                    .child(desc),
                            ),
                    )
                    .child(
                        div()
                            .id("banner-open-local")
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(10.0))
                            .bg(t.accent_blue)
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(0xFFFFFF))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| match this.route {
                                Route::Popular => this.load_popular_feed(true, cx),
                                Route::Bangumi => this.load_bangumi_ranking(cx),
                                _ => this.open_local_file_dialog(cx),
                            }))
                            .child(match app.route {
                                Route::Popular => "下一页热门",
                                Route::Bangumi => "↻ 刷新番剧榜",
                                _ => "实测本地视频",
                            }),
                    ),
            )
        })
        // Category pills + Refresh + Sort bar (hidden on Bangumi poster ranking)
        .when(app.route != Route::Bangumi, |d| {
            d.child(
                div()
                    .w_full()
                    .pt(px(6.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .children(categories.into_iter().map(|cat| {
                            let active = cat == selected_cat;
                            let bg = if active { t.accent_blue } else { t.bg_card };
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
                                .id(SharedString::from(format!("cat-{cat}")))
                                .h(px(32.0))
                                .px(px(15.0))
                                .rounded(px(16.0))
                                .bg(bg)
                                .border_1()
                                .border_color(if active {
                                    t.accent_blue
                                } else {
                                    t.border_subtle
                                })
                                .hover(move |s| s.bg(hover_bg))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(12.5))
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(fg)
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
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("btn-refresh-feed")
                                .h(px(32.0))
                                .px(px(12.0))
                                .rounded(px(10.0))
                                .bg(t.bg_card)
                                .border_1()
                                .border_color(t.border_subtle)
                                .hover(|s| s.bg(t.bg_card_hover).border_color(t.accent_blue))
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .text_size(px(12.0))
                                .text_color(t.text_primary)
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
                                .h(px(32.0))
                                .px(px(12.0))
                                .rounded(px(10.0))
                                .bg(t.bg_card)
                                .border_1()
                                .border_color(t.border_subtle)
                                .hover(|s| s.bg(t.bg_card_hover))
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_size(px(12.0))
                                .text_color(t.text_secondary)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.sort_mode = match this.sort_mode {
                                        "综合排序" => "最多播放",
                                        "最多播放" => "最新发布",
                                        _ => "综合排序",
                                    };
                                    cx.notify();
                                }))
                                .child(app.sort_mode)
                                .child("⌄"),
                        ),
                ),
        )
        })
        // Error notice if network call failed
        .when_some(app.feed_error.clone(), |d, err| {
            d.child(
                miuix_card(t)
                    .px(px(16.0))
                    .py(px(11.0))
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
        // Dedicated 5-column Portrait Poster Grid on Bangumi Route, otherwise 4-column Video Card Grid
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
                            .p(px(10.0))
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
                                            .top(px(8.0))
                                            .right(px(8.0))
                                            .child(glass_pill(item.badge.clone(), t, false)),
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
                                    .child(format!("{}播放 · 评分 {}", format_count(item.views), item.rating)),
                            )
                    })),
            )
        })
        // Responsive Adaptive 3/4/5-column Miuix Video Card Grid (180ms cover fade-in + right-click context menu!)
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
                            .id(SharedString::from(format!("video-card-{idx}")))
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
                                this.open_video_card(idx, cx);
                            }))
                            // 16:10 Squircle cover thumbnail + 180ms fade-in + frosted duration & badge pills
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .h(px(156.0))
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
                            // Video title (2-line crisp Chinese typography)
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
                            // Creator (clickable -> UP Space!) + views + date row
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
                                            .id(SharedString::from(format!("home-up-{idx}")))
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
}
