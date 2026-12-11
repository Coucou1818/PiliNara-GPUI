use gpui::prelude::FluentBuilder;
use gpui::*;
use pili_bili::{format_duration, format_relative_time};

use crate::components::miuix::{glass_pill, miuix_card};
use crate::covers::generate_cover;
use crate::state::{LibraryTab, PiliApp, VideoCardItem};

/// Personal Library Page: Watch History (with Resume Playback), Favorites Folders, and Watch Later.
pub fn render_library_page(
    app: &PiliApp,
    window: &Window,
    cx: &mut Context<PiliApp>,
) -> impl IntoElement {
    let t = &app.theme;
    let cols = app.adaptive_grid_cols(window, false);
    let active_tab = app.library_tab;

    div()
        .id("library-scroll")
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_y_scroll()
        .px(px(22.0))
        .pb(px(28.0))
        .pt(px(6.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        // Header with Miuix Segmented Tabs (观看历史 / 我的收藏 / 稍后再看)
        .child(
            miuix_card(t)
                .px(px(18.0))
                .py(px(12.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(14.0))
                        .child(
                            div()
                                .text_size(px(16.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(t.text_primary)
                                .child("个人片库"),
                        )
                        .child(
                            div()
                                .p(px(3.0))
                                .rounded(px(12.0))
                                .bg(t.bg_elevated)
                                .border_1()
                                .border_color(t.border_subtle)
                                .flex()
                                .items_center()
                                .gap(px(3.0))
                                .children(LibraryTab::ALL.into_iter().map(|tab| {
                                    let sel = tab == active_tab;
                                    div()
                                        .id(SharedString::from(format!("lib-tab-{}", tab.label())))
                                        .h(px(28.0))
                                        .px(px(13.0))
                                        .rounded(px(9.0))
                                        .bg(if sel {
                                            t.accent_blue
                                        } else {
                                            Hsla::transparent_black()
                                        })
                                        .hover(move |s| {
                                            if sel {
                                                s.bg(t.accent_blue)
                                            } else {
                                                s.bg(t.bg_card_hover)
                                            }
                                        })
                                        .flex()
                                        .items_center()
                                        .text_size(px(12.0))
                                        .font_weight(if sel {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(if sel {
                                            rgb(0xFFFFFF).into()
                                        } else {
                                            t.text_secondary
                                        })
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_library_tab(tab, cx);
                                        }))
                                        .child(tab.label())
                                })),
                        ),
                )
                .child(
                    div()
                        .id("btn-lib-refresh")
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
                            if !this.user.is_login {
                                this.open_login_modal(cx);
                                return;
                            }
                            match this.library_tab {
                                LibraryTab::History => this.load_history(false, cx),
                                LibraryTab::Favorites => this.load_fav_folders(cx),
                                LibraryTab::WatchLater => this.load_watch_later(cx),
                            }
                        }))
                        .child(if !app.user.is_login {
                            "🔑 扫码登录"
                        } else {
                            "↻ 刷新"
                        }),
                ),
        )
        // Error or login prompt
        .when_some(app.library_error.clone(), |d, err| {
            d.child(
                miuix_card(t)
                    .px(px(16.0))
                    .py(px(12.0))
                    .border_color(rgba(0xE11D4866))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_size(px(12.5)).text_color(rgb(0xFB7185)).child(err))
                    .child(
                        div()
                            .id("btn-lib-login")
                            .px(px(12.0))
                            .py(px(5.0))
                            .rounded(px(9.0))
                            .bg(t.accent_blue)
                            .text_size(px(12.0))
                            .text_color(rgb(0xFFFFFF))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| this.open_login_modal(cx)))
                            .child("去扫码登录"),
                    ),
            )
        })
        // Tab body
        .child(match active_tab {
            LibraryTab::History => render_history_tab(app, cols, cx).into_any_element(),
            LibraryTab::Favorites => render_favorites_tab(app, cols, cx).into_any_element(),
            LibraryTab::WatchLater => render_watch_later_tab(app, cols, cx).into_any_element(),
        })
}

fn render_history_tab(app: &PiliApp, cols: u16, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .when(app.history_items.is_empty() && !app.history_loading, |d| {
            d.child(
                miuix_card(t)
                    .p(px(24.0))
                    .text_size(px(13.0))
                    .text_color(t.text_muted)
                    .child("暂无观看历史记录（点击卡片支持自动断点续播）"),
            )
        })
        .when(!app.history_items.is_empty(), |d| {
            d.child(
                div()
                    .w_full()
                    .grid()
                    .grid_cols(cols)
                    .gap(px(16.0))
                    .children(app.history_items.iter().enumerate().map(|(idx, item)| {
                        let cover = app
                            .cover_cache
                            .get(&item.cover_url)
                            .cloned()
                            .unwrap_or_else(|| generate_cover(idx % 8, 320, 200));
                        let alpha = app.cover_alpha(&item.cover_url);
                        let bvid = item.bvid.clone();
                        let bvid_ctx = item.bvid.clone();
                        let aid = item.aid;
                        let cid = item.cid;
                        let title_ctx: SharedString = item.title.clone().into();
                        let up_ctx: SharedString = item.up_name.clone().into();
                        let up_mid = item.up_mid;
                        let progress_sec = item.progress_sec;
                        let dur = item.duration_sec.max(1);
                        let ratio = if progress_sec < 0 {
                            1.0f32
                        } else {
                            (progress_sec as f32 / dur as f32).clamp(0.0, 1.0)
                        };
                        let resume_badge = if progress_sec < 0 {
                            "已看完".to_string()
                        } else if progress_sec > 5 {
                            format!("续播 {}", format_duration(progress_sec as u64))
                        } else {
                            format_duration(item.duration_sec)
                        };

                        miuix_card(t)
                            .id(SharedString::from(format!("hist-card-{idx}")))
                            .p(px(10.0))
                            .flex()
                            .flex_col()
                            .gap(px(9.0))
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
                                let resume = if this.auto_resume_history && progress_sec > 5 {
                                    progress_sec as f64
                                } else {
                                    0.0
                                };
                                this.open_bili_video_at(bvid.clone(), cid, resume, cx);
                            }))
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .h(px(152.0))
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
                                    // Delete history button
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("hist-del-{idx}")))
                                            .absolute()
                                            .top(px(7.0))
                                            .right(px(7.0))
                                            .w(px(24.0))
                                            .h(px(24.0))
                                            .rounded(px(8.0))
                                            .bg(rgba(0x10141EC8))
                                            .hover(|s| s.bg(rgb(0xE11D48)))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(12.0))
                                            .text_color(rgb(0xFFFFFF))
                                            .cursor_pointer()
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation()
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.delete_history(idx, cx);
                                            }))
                                            .child("×"),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .left(px(8.0))
                                            .bottom(px(10.0))
                                            .child(glass_pill(resume_badge, t, true)),
                                    )
                                    // Bottom watched progress bar!
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .right_0()
                                            .bottom_0()
                                            .h(px(4.0))
                                            .bg(rgba(0x00000080))
                                            .child(
                                                div()
                                                    .w(relative(ratio))
                                                    .h_full()
                                                    .bg(t.accent_blue),
                                            ),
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
                                    .child(item.title.clone()),
                            )
                            .child(
                                div()
                                    .px(px(2.0))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_size(px(11.0))
                                    .text_color(t.text_muted)
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("hist-up-{idx}")))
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
                                            .child(item.up_name.clone()),
                                    )
                                    .child(format_relative_time(item.view_at)),
                            )
                    })),
            )
        })
        .when(!app.history_items.is_empty() && app.history_cursor.1 > 0, |d| {
            d.child(
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .id("btn-hist-more")
                            .h(px(36.0))
                            .px(px(22.0))
                            .rounded(px(13.0))
                            .bg(t.bg_card)
                            .border_1()
                            .border_color(t.border_subtle)
                            .hover(|s| s.bg(t.bg_card_hover).border_color(t.accent_blue))
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .text_color(t.text_primary)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| this.load_history(true, cx)))
                            .child(if app.history_loading {
                                "↻ 加载中..."
                            } else {
                                "加载更多历史 ↓"
                            }),
                    ),
            )
        })
}

fn render_favorites_tab(app: &PiliApp, cols: u16, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(14.0))
        // Folder pills bar
        .when(!app.fav_folders.is_empty(), |d| {
            d.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .children(app.fav_folders.iter().map(|f| {
                        let active = f.id == app.selected_fav_id;
                        let fid = f.id;
                        div()
                            .id(SharedString::from(format!("fav-folder-{fid}")))
                            .h(px(32.0))
                            .px(px(13.0))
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
                            .gap(px(6.0))
                            .text_size(px(12.0))
                            .text_color(if active {
                                rgb(0xFFFFFF).into()
                            } else {
                                t.text_primary
                            })
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.select_fav_folder(fid, cx);
                            }))
                            .child(f.title.clone())
                            .child(
                                div()
                                    .font_family(t.font_mono)
                                    .text_size(px(10.5))
                                    .opacity(0.75)
                                    .child(format!("{}", f.media_count)),
                            )
                    })),
            )
        })
        .child(render_library_card_grid(app, &app.fav_cards, cols, false, cx))
        .when(app.fav_has_more, |d| {
            d.child(
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .id("btn-fav-more")
                            .h(px(36.0))
                            .px(px(22.0))
                            .rounded(px(13.0))
                            .bg(t.bg_card)
                            .border_1()
                            .border_color(t.border_subtle)
                            .hover(|s| s.bg(t.bg_card_hover).border_color(t.accent_blue))
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .text_color(t.text_primary)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| this.load_fav_medias(true, cx)))
                            .child(if app.fav_loading {
                                "↻ 加载中..."
                            } else {
                                "加载更多收藏 ↓"
                            }),
                    ),
            )
        })
}

fn render_watch_later_tab(app: &PiliApp, cols: u16, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .when(app.watch_later_cards.is_empty() && !app.watch_later_loading, |d| {
            d.child(
                miuix_card(t)
                    .p(px(24.0))
                    .text_size(px(13.0))
                    .text_color(t.text_muted)
                    .child("「稍后再看」队列为空，右键点击任意视频卡片即可快速添加"),
            )
        })
        .when(!app.watch_later_cards.is_empty(), |d| {
            d.child(render_library_card_grid(
                app,
                &app.watch_later_cards,
                cols,
                true,
                cx,
            ))
        })
}

fn render_library_card_grid(
    app: &PiliApp,
    cards: &[VideoCardItem],
    cols: u16,
    show_remove_wl: bool,
    cx: &mut Context<PiliApp>,
) -> impl IntoElement {
    let t = &app.theme;
    div()
        .w_full()
        .grid()
        .grid_cols(cols)
        .gap(px(16.0))
        .children(cards.iter().enumerate().map(|(idx, card)| {
            let cover = app.resolve_cover(card);
            let alpha = app.cover_alpha(&card.cover_url);
            let bvid = card.bvid.clone();
            let bvid_ctx = card.bvid.clone();
            let aid = card.aid;
            let cid = card.cid;
            let title_ctx = card.title.clone();
            let up_ctx = card.up_name.clone();
            let up_mid = card.up_mid;

            miuix_card(t)
                .id(SharedString::from(format!(
                    "lib-card-{}-{idx}",
                    if show_remove_wl { "wl" } else { "fav" }
                )))
                .p(px(10.0))
                .flex()
                .flex_col()
                .gap(px(9.0))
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
                    this.open_bili_video_fast(bvid.clone(), cid, cx);
                }))
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(152.0))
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
                        .when(show_remove_wl, |el| {
                            el.child(
                                div()
                                    .id(SharedString::from(format!("wl-del-{idx}")))
                                    .absolute()
                                    .top(px(7.0))
                                    .right(px(7.0))
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(8.0))
                                    .bg(rgba(0x10141EC8))
                                    .hover(|s| s.bg(rgb(0xE11D48)))
                                    .text_size(px(10.5))
                                    .text_color(rgb(0xFFFFFF))
                                    .cursor_pointer()
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.remove_from_watch_later(idx, cx);
                                    }))
                                    .child("移出"),
                            )
                        })
                        .child(
                            div()
                                .absolute()
                                .left(px(8.0))
                                .bottom(px(8.0))
                                .child(glass_pill(card.duration_text.clone(), t, true)),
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
                        .child(card.title.clone()),
                )
                .child(
                    div()
                        .px(px(2.0))
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .text_size(px(11.0))
                        .text_color(t.text_muted)
                        .child(card.up_name.clone())
                        .child("·")
                        .child(card.views_text.clone()),
                )
        }))
}
