use gpui::prelude::FluentBuilder;
use gpui::*;
use pili_bili::{format_count, format_relative_time};

use crate::components::miuix::{miuix_card, segment_tab};
use crate::state::{format_time, InputTarget, InspectorTab, PiliApp, Route};
use crate::theme::MiuixTheme;

pub(super) fn render_inspector(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let tab = app.inspector_tab;
    let comment_tab_label: SharedString = if app.comments.is_empty() {
        "评论".into()
    } else {
        format!("评论 {}", app.comments.len()).into()
    };
    let dm_tab_label: SharedString = if app.danmaku_entries.is_empty() {
        "弹幕".into()
    } else {
        format!("弹幕 {}", app.danmaku_entries.len()).into()
    };

    // Top segmented tab sliding indicator: inner width = 320px; 6 tabs = 53.3px each
    let tab_pill_left = app.anims.inspector_tab_idx.value * 53.3;

    div()
        .w(px(356.0))
        .h_full()
        .rounded(px(20.0))
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border_subtle)
        .p(px(14.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        // Top segmented tabs with Miuix Folme Spring Gliding Indicator Pill
        .child(
            div()
                .relative()
                .w_full()
                .p(px(4.0))
                .rounded(px(13.0))
                .bg(t.bg_card)
                .border_1()
                .border_color(t.border_subtle)
                .flex()
                .items_center()
                .child(
                    div()
                        .absolute()
                        .top(px(4.0))
                        .left(px(4.0 + tab_pill_left))
                        .w(px(53.3))
                        .h(px(32.0))
                        .rounded(px(10.0))
                        .bg(linear_gradient(
                            135.0,
                            linear_color_stop(t.accent_blue, 0.0),
                            linear_color_stop(t.accent_cyan, 1.0),
                        ))
                        .shadow_sm(),
                )
                .child(segment_tab(
                    "tab-intro",
                    "简介",
                    tab == InspectorTab::Intro,
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.set_inspector_tab(InspectorTab::Intro, cx);
                    }),
                ))
                .child(segment_tab(
                    "tab-comments",
                    comment_tab_label,
                    tab == InspectorTab::Comments,
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.set_inspector_tab(InspectorTab::Comments, cx);
                    }),
                ))
                .child(segment_tab(
                    "tab-danmaku",
                    dm_tab_label,
                    tab == InspectorTab::Danmaku,
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.set_inspector_tab(InspectorTab::Danmaku, cx);
                    }),
                ))
                .child(segment_tab(
                    "tab-related",
                    "相关",
                    tab == InspectorTab::Related,
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.set_inspector_tab(InspectorTab::Related, cx);
                    }),
                ))
                .child(segment_tab(
                    "tab-notes",
                    "笔记",
                    tab == InspectorTab::Notes,
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.set_inspector_tab(InspectorTab::Notes, cx);
                    }),
                ))
                .child(segment_tab(
                    "tab-media",
                    "属性",
                    tab == InspectorTab::MediaInfo,
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.set_inspector_tab(InspectorTab::MediaInfo, cx);
                    }),
                )),
        )
        // Scrollable Inspector Body
        .child(
            div()
                .id("inspector-scroll")
                .flex_1()
                .w_full()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(match tab {
                    InspectorTab::Intro => render_intro_tab(app, cx).into_any_element(),
                    InspectorTab::Comments => render_comments_tab(app, cx).into_any_element(),
                    InspectorTab::Danmaku => render_danmaku_tab(app, cx).into_any_element(),
                    InspectorTab::Related => render_related_tab(app, cx).into_any_element(),
                    InspectorTab::Notes => {
                        super::notes_tab::render_notes_ai_tab(app, cx).into_any_element()
                    }
                    InspectorTab::MediaInfo => render_media_info_tab(app).into_any_element(),
                }),
        )
}

fn render_intro_tab(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let detail = app.video_detail.as_ref();

    let display_title: SharedString = detail
        .map(|d| d.title.clone().into())
        .or_else(|| {
            if !app.mpv_snap.media_title.is_empty() {
                Some(app.mpv_snap.media_title.clone().into())
            } else {
                None
            }
        })
        .unwrap_or_else(|| "等待载入视频...".into());

    let up_name: SharedString = detail
        .map(|d| d.up_name.clone().into())
        .unwrap_or_else(|| "本地媒体 / PiliNara".into());

    let up_avatar = detail.and_then(|d| app.cover_cache.get(&d.up_face).cloned());

    let up_sub: SharedString = detail
        .map(|d| format!("UID {} · {}", d.up_mid, d.bvid).into())
        .unwrap_or_else(|| "纯 Rust + GPUI 原生播放内核".into());

    let meta_line: SharedString = detail
        .map(|d| {
            format!(
                "{}播放 · {}弹幕 · {}",
                format_count(d.views),
                format_count(d.danmaku_count),
                format_relative_time(d.pubdate)
            )
            .into()
        })
        .unwrap_or_else(|| app.player_status.clone());

    let likes_str: SharedString = detail
        .map(|d| format_count(d.likes).into())
        .unwrap_or_else(|| "-".into());
    let coins_str: SharedString = detail
        .map(|d| format_count(d.coins).into())
        .unwrap_or_else(|| "-".into());
    let favs_str: SharedString = detail
        .map(|d| format_count(d.favorites).into())
        .unwrap_or_else(|| "-".into());
    let shares_str: SharedString = detail
        .map(|d| format_count(d.shares).into())
        .unwrap_or_else(|| "-".into());

    let synopsis: SharedString = detail
        .filter(|d| !d.desc.trim().is_empty())
        .map(|d| d.desc.clone().into())
        .unwrap_or_else(|| {
            "搭载 PiliNara 纯 Rust + GPUI 原生播放内核与 pili_core 多 CDN 并发代理加速，支持 @pilinara_norm 响度均衡与 alimiter 400% 防削波增益。".into()
        });

    let share_bvid = detail.map(|d| d.bvid.clone());

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        // Creator card (clickable avatar/name opens UP Creator Space!)
        .child({
            let up_mid = detail.map(|d| d.up_mid).unwrap_or(0);
            miuix_card(t)
                .p(px(12.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .id("inspector-open-up-space")
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if up_mid > 0 {
                                this.open_up_space(up_mid, cx);
                            }
                        }))
                        .child(
                            div()
                                .w(px(38.0))
                                .h(px(38.0))
                                .rounded_full()
                                .overflow_hidden()
                                .bg(linear_gradient(
                                    135.0,
                                    linear_color_stop(t.accent_blue, 0.0),
                                    linear_color_stop(t.accent_cyan, 1.0),
                                ))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(match up_avatar {
                                    Some(av) => img(av)
                                        .w_full()
                                        .h_full()
                                        .object_fit(ObjectFit::Cover)
                                        .into_any_element(),
                                    None => div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xFFFFFF))
                                        .child("UP")
                                        .into_any_element(),
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(t.text_primary)
                                        .child(up_name),
                                )
                                .child(
                                    div()
                                        .font_family(t.font_mono)
                                        .text_size(px(10.5))
                                        .text_color(t.text_muted)
                                        .child(up_sub),
                                ),
                        ),
                )
                .child(
                    div()
                        .id("btn-follow")
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(14.0))
                        .bg(if app.followed {
                            t.bg_elevated
                        } else {
                            t.accent_blue
                        })
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if app.followed {
                            t.text_secondary
                        } else {
                            rgb(0xFFFFFF).into()
                        })
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_follow(cx);
                        }))
                        .child(if app.followed { "已关注" } else { "+ 关注" }),
                )
        })
        // Video title + metadata
        .child(
            div()
                .px(px(2.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(14.5))
                        .line_height(px(21.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(t.text_primary)
                        .child(display_title),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(11.5))
                        .text_color(t.text_muted)
                        .child(meta_line),
                ),
        )
        // 4-button Miuix Squircle Action Grid (Real Bilibili Like / Coin / Fav / Share)
        .child(
            div()
                .w_full()
                .grid()
                .grid_cols(4)
                .gap(px(8.0))
                .child(action_tile(
                    "act-like",
                    "👍",
                    "点赞",
                    likes_str,
                    app.liked,
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_like(cx);
                    }),
                ))
                .child(action_tile(
                    "act-coin",
                    "◎",
                    "投币",
                    coins_str,
                    app.coined,
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.send_coin(cx);
                    }),
                ))
                .child(action_tile(
                    "act-fav",
                    "★",
                    "收藏",
                    favs_str,
                    app.faved,
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_fav(cx);
                    }),
                ))
                .child(action_tile(
                    "act-share",
                    "↗",
                    "分享",
                    shares_str,
                    false,
                    t,
                    cx.listener(move |this, _, _, cx| {
                        if let Some(bv) = &share_bvid {
                            let url = format!("https://www.bilibili.com/video/{bv}");
                            cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
                            this.show_toast(format!("已复制链接：{url}"), cx);
                        } else {
                            this.show_toast("当前为本地媒体文件", cx);
                        }
                    }),
                )),
        )
        // One-Click Rust Multi-Thread Downloader + Lossless MP4 Muxer Bar
        .when(app.play_data.is_some(), |d| {
            d.child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("btn-cache-mp4")
                            .flex_1()
                            .h(px(36.0))
                            .px(px(12.0))
                            .rounded(px(12.0))
                            .bg(t.accent_blue_soft)
                            .border_1()
                            .border_color(t.accent_blue)
                            .hover(|s| s.bg(t.accent_blue))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.0))
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_primary)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.start_current_video_download(cx);
                            }))
                            .child("↓ 缓存为无损 MP4（Rust 多线程）"),
                    )
                    .child(
                        div()
                            .id("btn-goto-downloads")
                            .h(px(36.0))
                            .px(px(11.0))
                            .rounded(px(12.0))
                            .bg(t.bg_card)
                            .border_1()
                            .border_color(t.border_subtle)
                            .hover(|s| s.bg(t.bg_card_hover))
                            .flex()
                            .items_center()
                            .text_size(px(11.5))
                            .text_color(t.text_secondary)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.navigate(Route::Download, cx);
                            }))
                            .child("队列"),
                    ),
            )
        })
        // Synopsis
        .child(
            div()
                .px(px(4.0))
                .text_size(px(12.0))
                .line_height(px(18.5))
                .text_color(t.text_secondary)
                .child(synopsis),
        )
        // Real Episode list
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(7.0))
                .child(
                    div()
                        .px(px(2.0))
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(format!(
                            "分集列表 ({}/{})",
                            app.current_episode + 1,
                            app.episodes.len().max(1)
                        )),
                )
                .children(app.episodes.iter().map(|ep| {
                    let idx = ep.index;
                    let active = idx == app.current_episode;
                    div()
                        .id(SharedString::from(format!("ep-{idx}")))
                        .w_full()
                        .h(px(42.0))
                        .px(px(12.0))
                        .rounded(px(12.0))
                        .bg(if active {
                            t.accent_blue_soft
                        } else {
                            t.bg_card
                        })
                        .border_1()
                        .border_color(if active {
                            t.accent_blue
                        } else {
                            t.border_subtle
                        })
                        .hover(|s| {
                            s.bg(if active {
                                t.accent_blue_soft
                            } else {
                                t.bg_card_hover
                            })
                        })
                        .flex()
                        .items_center()
                        .justify_between()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.switch_episode(idx, cx);
                        }))
                        .child(
                            div()
                                .flex_1()
                                .overflow_hidden()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .font_family(t.font_mono)
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if active {
                                            t.accent_blue
                                        } else {
                                            t.text_muted
                                        })
                                        .child(ep.code.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(if active {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(t.text_primary)
                                        .child(ep.title.clone()),
                                ),
                        )
                        .child(
                            div()
                                .font_family(t.font_mono)
                                .text_size(px(11.0))
                                .text_color(if active {
                                    t.accent_cyan
                                } else {
                                    t.text_muted
                                })
                                .child(if active {
                                    SharedString::from("ılı")
                                } else {
                                    ep.duration.clone()
                                }),
                        )
                })),
        )
}

fn action_tile(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    count: SharedString,
    active: bool,
    t: &MiuixTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .py(px(10.0))
        .rounded(px(14.0))
        .bg(if active {
            t.accent_blue_soft
        } else {
            t.bg_card
        })
        .border_1()
        .border_color(if active {
            t.accent_blue
        } else {
            t.border_subtle
        })
        .hover(|s| s.bg(t.bg_card_hover))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(3.0))
        .cursor_pointer()
        .on_click(on_click)
        .child(
            div()
                .text_size(px(14.0))
                .text_color(if active {
                    t.accent_blue
                } else {
                    t.text_primary
                })
                .child(icon),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(t.text_secondary)
                .child(label),
        )
        .child(
            div()
                .font_family(t.font_mono)
                .text_size(px(10.5))
                .text_color(t.text_muted)
                .child(count),
        )
}

fn render_comments_tab(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let focused = app.input_target == InputTarget::CommentCompose;
    let draft = app.comment_draft.clone();
    let marked = app.comment_marked_text.clone();
    let has_text = !draft.is_empty() || !marked.is_empty();
    let entity = cx.entity();
    let focus_handle = app.focus_handle.clone();
    let reply_label = app
        .comment_reply_target
        .as_ref()
        .map(|(_, _, who)| who.clone());

    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        // Header: Hot / New Sort Switch
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .p(px(2.0))
                        .rounded(px(9.0))
                        .bg(t.bg_card)
                        .border_1()
                        .border_color(t.border_subtle)
                        .flex()
                        .items_center()
                        .gap(px(2.0))
                        .child(
                            div()
                                .id("cmt-sort-hot")
                                .px(px(10.0))
                                .py(px(3.0))
                                .rounded(px(7.0))
                                .bg(if app.comment_sort_hot {
                                    t.accent_blue
                                } else {
                                    Hsla::transparent_black()
                                })
                                .text_size(px(11.0))
                                .text_color(if app.comment_sort_hot {
                                    rgb(0xFFFFFF).into()
                                } else {
                                    t.text_secondary
                                })
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.set_comment_sort(true, cx);
                                }))
                                .child("最热"),
                        )
                        .child(
                            div()
                                .id("cmt-sort-new")
                                .px(px(10.0))
                                .py(px(3.0))
                                .rounded(px(7.0))
                                .bg(if !app.comment_sort_hot {
                                    t.accent_blue
                                } else {
                                    Hsla::transparent_black()
                                })
                                .text_size(px(11.0))
                                .text_color(if !app.comment_sort_hot {
                                    rgb(0xFFFFFF).into()
                                } else {
                                    t.text_secondary
                                })
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.set_comment_sort(false, cx);
                                }))
                                .child("最新"),
                        ),
                )
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_size(px(10.5))
                        .text_color(t.text_muted)
                        .child(if app.comment_loading {
                            "加载中...".into()
                        } else {
                            format!("{} 条评论", app.comments.len())
                        }),
                ),
        )
        // Native IME Comment / Reply Compose Box
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .when_some(reply_label, |d, who| {
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(8.0))
                            .bg(t.accent_blue_soft)
                            .text_size(px(11.0))
                            .text_color(t.accent_blue)
                            .child(format!("回复 @{who}"))
                            .child(
                                div()
                                    .id("cmt-cancel-reply")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.comment_reply_target = None;
                                        cx.notify();
                                    }))
                                    .child("× 取消"),
                            ),
                    )
                })
                .child(
                    div()
                        .id("cmt-compose-box")
                        .relative()
                        .h(px(38.0))
                        .px(px(10.0))
                        .rounded(px(12.0))
                        .bg(t.bg_card)
                        .border_1()
                        .border_color(if focused {
                            t.accent_blue
                        } else {
                            t.border_subtle
                        })
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .cursor_text()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.focus_comment_input(this.comment_reply_target.clone(), window, cx);
                        }))
                        .when(focused, |d| {
                            d.child(div().absolute().inset_0().child(canvas(
                                |_, _, _| {},
                                move |bounds, _, window, cx| {
                                    window.handle_input(
                                        &focus_handle,
                                        ElementInputHandler::new(bounds, entity.clone()),
                                        cx,
                                    );
                                },
                            )))
                        })
                        .child(
                            div()
                                .flex_1()
                                .overflow_hidden()
                                .flex()
                                .items_center()
                                .child(if has_text {
                                    div()
                                        .flex()
                                        .items_center()
                                        .text_size(px(12.0))
                                        .text_color(t.text_primary)
                                        .child(draft)
                                        .when(!marked.is_empty(), |m| {
                                            m.child(
                                                div()
                                                    .text_color(t.accent_cyan)
                                                    .border_b_1()
                                                    .border_color(t.accent_cyan)
                                                    .child(marked),
                                            )
                                        })
                                        .into_any_element()
                                } else {
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(t.text_muted)
                                        .child("发一条友善的评论（支持中文输入，Enter 发布）...")
                                        .into_any_element()
                                }),
                        )
                        .child(
                            div()
                                .id("cmt-submit-btn")
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded(px(8.0))
                                .bg(t.accent_blue)
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xFFFFFF))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.submit_comment(cx);
                                }))
                                .child("发布"),
                        ),
                ),
        )
        .when(app.comments.is_empty(), |d| {
            d.child(
                miuix_card(t)
                    .p(px(16.0))
                    .text_size(px(12.5))
                    .text_color(t.text_muted)
                    .child("正在拉取热门评论，或当前视频暂无公开热评..."),
            )
        })
        .children(app.comments.iter().enumerate().map(|(idx, c)| {
            let rpid = c.rpid;
            let mid = c.mid;
            let author = c.author.clone();
            let author_for_reply = c.author.clone();
            let expanded = app.expanded_sub_rpid == Some(rpid);
            let timestamps = extract_comment_timestamps(&c.content);
            let emotes = extract_comment_emotes(&c.content);

            miuix_card(t)
                .id(SharedString::from(format!("cmt-card-{idx}-{rpid}")))
                .p(px(12.0))
                .flex()
                .flex_col()
                .gap(px(7.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id(SharedString::from(format!("cmt-author-{idx}-{mid}")))
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(t.text_primary)
                                        .cursor_pointer()
                                        .hover(|s| s.text_color(t.accent_blue))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if mid > 0 {
                                                this.open_up_space(mid, cx);
                                            }
                                        }))
                                        .child(author),
                                )
                                .child(
                                    div()
                                        .px(px(5.0))
                                        .py(px(1.0))
                                        .rounded(px(5.0))
                                        .bg(t.accent_blue_soft)
                                        .font_family(t.font_mono)
                                        .text_size(px(9.5))
                                        .text_color(t.accent_blue)
                                        .child(c.badge.clone()),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(t.text_muted)
                                .child(c.time.clone()),
                        ),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .line_height(px(18.0))
                        .text_color(t.text_secondary)
                        .child(c.content.clone()),
                )
                // Bilibili [emote] styled chips + clickable timestamp seek pills (e.g. 03:15)!
                .when(!timestamps.is_empty() || !emotes.is_empty(), |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(5.0))
                            .children(timestamps.into_iter().enumerate().map(|(ti, (label, sec))| {
                                let label_osd = label.clone();
                                div()
                                    .id(SharedString::from(format!("cmt-ts-{idx}-{ti}")))
                                    .px(px(7.0))
                                    .py(px(2.0))
                                    .rounded(px(7.0))
                                    .bg(t.accent_blue_soft)
                                    .border_1()
                                    .border_color(t.accent_blue.opacity(0.6))
                                    .hover(|s| s.bg(t.accent_blue).text_color(rgb(0xFFFFFF)))
                                    .font_family(t.font_mono)
                                    .text_size(px(10.5))
                                    .text_color(t.accent_blue)
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.mpv_snap.has_media {
                                            this.mpv.seek_absolute(sec);
                                            this.mpv_snap.position_sec = sec;
                                        } else {
                                            this.demo_pos_sec = sec;
                                        }
                                        this.show_osd(format!("⏱ 空降跳转至 {label_osd}"), None, cx);
                                    }))
                                    .child(format!("⏱ {label}"))
                            }))
                            .children(emotes.into_iter().map(|em| {
                                div()
                                    .px(px(6.0))
                                    .py(px(1.5))
                                    .rounded(px(6.0))
                                    .bg(t.bg_elevated)
                                    .text_size(px(10.5))
                                    .text_color(t.accent_cyan)
                                    .child(em)
                            })),
                    )
                })
                // Comment attached pictures -> click opens Lightbox preview!
                .when(!c.pictures.is_empty(), |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.0))
                            .children(c.pictures.iter().enumerate().map(|(pi, pic_url)| {
                                let url = pic_url.clone();
                                let img_opt = app.cover_cache.get(pic_url).cloned();
                                div()
                                    .id(SharedString::from(format!("cmt-pic-{idx}-{pi}")))
                                    .w(px(78.0))
                                    .h(px(58.0))
                                    .rounded(px(8.0))
                                    .overflow_hidden()
                                    .bg(t.bg_elevated)
                                    .border_1()
                                    .border_color(t.border_subtle)
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_lightbox(url.clone(), cx);
                                    }))
                                    .when_some(img_opt, |el, h| {
                                        el.child(img(h).w_full().h_full().object_fit(ObjectFit::Cover))
                                    })
                            })),
                    )
                })
                // Footer: Like + Reply + Sub-Replies Drawer toggle
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(
                            div()
                                .id(SharedString::from(format!("cmt-like-{idx}-{rpid}")))
                                .font_family(t.font_mono)
                                .text_size(px(11.0))
                                .text_color(if c.liked {
                                    t.accent_blue
                                } else {
                                    t.text_muted
                                })
                                .cursor_pointer()
                                .hover(|s| s.text_color(t.accent_blue))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.toggle_comment_like(rpid, cx);
                                }))
                                .child(format!("👍 {}", c.likes)),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("cmt-reply-{idx}-{rpid}")))
                                .text_size(px(11.0))
                                .text_color(t.text_muted)
                                .cursor_pointer()
                                .hover(|s| s.text_color(t.text_primary))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.focus_comment_input(
                                        Some((rpid, rpid, author_for_reply.clone())),
                                        window,
                                        cx,
                                    );
                                }))
                                .child("回复"),
                        )
                        .when(c.rcount > 0, |d| {
                            d.child(
                                div()
                                    .id(SharedString::from(format!("cmt-sub-{idx}-{rpid}")))
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.accent_blue)
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_sub_replies(rpid, cx);
                                    }))
                                    .child(if expanded {
                                        "收起回复 ⌃".to_string()
                                    } else {
                                        format!("查看 {} 条楼中楼 ›", c.rcount)
                                    }),
                            )
                        }),
                )
                // Expanded Sub-Replies Drawer!
                .when(expanded, |d| {
                    d.child(
                        div()
                            .mt(px(4.0))
                            .p(px(9.0))
                            .rounded(px(10.0))
                            .bg(t.bg_elevated)
                            .border_1()
                            .border_color(t.border_subtle)
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .when(app.sub_replies_loading, |el| {
                                el.child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(t.text_muted)
                                        .child("正在加载楼中楼回复..."),
                                )
                            })
                            .children(app.sub_replies.iter().enumerate().map(|(si, sub)| {
                                let sub_rpid = sub.rpid;
                                let sub_author = sub.author.clone();
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(t.text_primary)
                                                    .child(sub.author.clone()),
                                            )
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "sub-reply-btn-{idx}-{si}"
                                                    )))
                                                    .text_size(px(10.5))
                                                    .text_color(t.accent_blue)
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(
                                                        move |this, _, window, cx| {
                                                            this.focus_comment_input(
                                                                Some((
                                                                    rpid,
                                                                    sub_rpid,
                                                                    sub_author.clone(),
                                                                )),
                                                                window,
                                                                cx,
                                                            );
                                                        },
                                                    ))
                                                    .child("回复"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .line_height(px(16.5))
                                            .text_color(t.text_secondary)
                                            .child(sub.content.clone()),
                                    )
                            })),
                    )
                })
        }))
        .when(app.comment_has_more, |d| {
            d.child(
                div()
                    .id("btn-cmt-load-more")
                    .h(px(34.0))
                    .rounded(px(11.0))
                    .bg(t.bg_card)
                    .border_1()
                    .border_color(t.border_subtle)
                    .hover(|s| s.bg(t.bg_card_hover).border_color(t.accent_blue))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.0))
                    .text_color(t.text_primary)
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.load_comments_page(true, cx);
                    }))
                    .child(if app.comment_loading {
                        "↻ 加载中..."
                    } else {
                        "加载更多评论 ↓"
                    }),
            )
        })
}

fn extract_comment_timestamps(text: &str) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() && out.len() < 4 {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b':') {
                i += 1;
            }
            let token = &text[start..i];
            if token.contains(':') {
                let parts: Vec<u64> = token
                    .split(':')
                    .filter_map(|p| p.parse::<u64>().ok())
                    .collect();
                let sec = match parts.as_slice() {
                    [m, s] if *s < 60 => Some(*m * 60 + *s),
                    [h, m, s] if *m < 60 && *s < 60 => Some(*h * 3600 + *m * 60 + *s),
                    _ => None,
                };
                if let Some(s) = sec {
                    if !out.iter().any(|(l, _)| l == token) {
                        out.push((token.to_string(), s as f64));
                    }
                }
            }
        } else {
            i += 1;
        }
    }
    out
}

fn extract_comment_emotes(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(s) = rest.find('[') {
        let after = &rest[s + 1..];
        if let Some(e) = after.find(']') {
            let tag = &after[..e];
            let count = tag.chars().count();
            if count > 0 && count <= 10 && !tag.contains('\n') {
                let pretty = match tag {
                    "doge" => "🐶 doge".into(),
                    "笑哭" => "😂 笑哭".into(),
                    "脱单doge" => "🐕 脱单doge".into(),
                    "点赞" | "支持" => "👍 支持".into(),
                    "妙啊" => "✨ 妙啊".into(),
                    "吃瓜" => "🍉 吃瓜".into(),
                    "思考" => "🤔 思考".into(),
                    "打call" => "🎉 打call".into(),
                    other => format!("☺ {other}"),
                };
                if !out.contains(&pretty) && out.len() < 4 {
                    out.push(pretty);
                }
            }
            rest = &after[e + 1..];
        } else {
            break;
        }
    }
    out
}

fn render_danmaku_tab(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let focused = app.input_target == InputTarget::DanmakuCompose;
    let draft = app.danmaku_draft.clone();
    let marked = app.danmaku_marked_text.clone();
    let has_text = !draft.is_empty() || !marked.is_empty();
    let entity = cx.entity();
    let focus_handle = app.focus_handle.clone();

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        // Real Native IME Danmaku Composer (POST /x/v2/dm/post)
        .child(
            div()
                .id("dm-compose-box")
                .relative()
                .h(px(38.0))
                .px(px(10.0))
                .rounded(px(12.0))
                .bg(t.bg_card)
                .border_1()
                .border_color(if focused {
                    t.accent_blue
                } else {
                    t.border_subtle
                })
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .cursor_text()
                .on_click(cx.listener(|this, _, window, cx| {
                    this.focus_danmaku_input(window, cx);
                }))
                .when(focused, |d| {
                    d.child(div().absolute().inset_0().child(canvas(
                        |_, _, _| {},
                        move |bounds, _, window, cx| {
                            window.handle_input(
                                &focus_handle,
                                ElementInputHandler::new(bounds, entity.clone()),
                                cx,
                            );
                        },
                    )))
                })
                .child(
                    div()
                        .flex_1()
                        .overflow_hidden()
                        .flex()
                        .items_center()
                        .child(if has_text {
                            div()
                                .flex()
                                .items_center()
                                .text_size(px(12.0))
                                .text_color(t.text_primary)
                                .child(draft)
                                .when(!marked.is_empty(), |m| {
                                    m.child(
                                        div()
                                            .text_color(t.accent_cyan)
                                            .border_b_1()
                                            .border_color(t.accent_cyan)
                                            .child(marked),
                                    )
                                })
                                .when(focused, |c| {
                                    c.child(
                                        div()
                                            .w(px(1.5))
                                            .h(px(14.0))
                                            .ml(px(1.5))
                                            .bg(t.accent_cyan),
                                    )
                                })
                                .into_any_element()
                        } else {
                            div()
                                .text_size(px(12.0))
                                .text_color(t.text_muted)
                                .child(if focused {
                                    "输入弹幕内容，按 Enter 发射..."
                                } else {
                                    "发一条友善的弹幕见证当下（点击输入）..."
                                })
                                .into_any_element()
                        }),
                )
                .child(
                    div()
                        .id("dm-send-btn")
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded(px(8.0))
                        .bg(t.accent_blue)
                        .hover(|s| s.bg(rgb(0x3B8BFF)))
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xFFFFFF))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.submit_danmaku(cx);
                        }))
                        .child(if app.danmaku_sending { "发送中" } else { "发射" }),
                ),
        )
        .when(app.danmaku_entries.is_empty(), |d| {
            d.child(
                miuix_card(t)
                    .p(px(16.0))
                    .text_size(px(12.5))
                    .text_color(t.text_muted)
                    .child("暂无弹幕记录，打开任意 B 站视频自动拉取真实 XML 弹幕并生成高能曲线"),
            )
        })
        .children(app.danmaku_entries.iter().take(120).enumerate().map(|(i, dm)| {
            let jump_sec = dm.time_sec;
            miuix_card(t)
                .id(SharedString::from(format!("dm-row-{i}")))
                .px(px(12.0))
                .py(px(7.0))
                .hover(|s| s.bg(t.bg_card_hover))
                .flex()
                .items_center()
                .gap(px(10.0))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.mpv_snap.has_media {
                        this.mpv.seek_absolute(jump_sec);
                        this.mpv_snap.position_sec = jump_sec;
                    } else {
                        this.demo_pos_sec = jump_sec;
                    }
                    cx.notify();
                }))
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_size(px(11.0))
                        .text_color(t.accent_cyan)
                        .child(format_time(dm.time_sec)),
                )
                .child(
                    div()
                        .flex_1()
                        .text_size(px(12.0))
                        .text_color(t.text_primary)
                        .child(dm.text.clone()),
                )
        }))
}

fn render_related_tab(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let source = if !app.related_videos.is_empty() {
        &app.related_videos
    } else {
        &app.cards
    };

    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .children(source.iter().take(10).enumerate().map(|(i, card)| {
            let bvid = card.bvid.clone();
            let cover = app.resolve_cover(card);
            miuix_card(t)
                .id(SharedString::from(format!("rel-{i}")))
                .p(px(8.0))
                .hover(|s| s.bg(t.bg_card_hover))
                .flex()
                .gap(px(10.0))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !bvid.is_empty() {
                        this.open_bili_video(bvid.clone(), cx);
                    }
                }))
                .child(
                    div()
                        .w(px(110.0))
                        .h(px(66.0))
                        .rounded(px(9.0))
                        .overflow_hidden()
                        .bg(t.bg_elevated)
                        .child(img(cover).w_full().h_full().object_fit(ObjectFit::Cover)),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(12.0))
                                .line_height(px(17.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.text_primary)
                                .child(card.title.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(t.text_muted)
                                .child(format!("{} · {}", card.up_name, card.views_text)),
                        ),
                )
        }))
}

/// Media Inspector tab showing live libmpv, VolumeMeta 2-pass loudnorm, and pili_core proxy telemetry.
fn render_media_info_tab(app: &PiliApp) -> impl IntoElement {
    let t = &app.theme;
    let s = &app.mpv_snap;
    let vol_meta_desc = app
        .play_data
        .as_ref()
        .and_then(|p| p.volume.as_ref())
        .filter(|v| v.is_valid())
        .map(|v| {
            format!(
                "2-Pass 响度：测得 {:.1} LUFS · LRA {:.1} -> 目标 {:.1} LUFS",
                v.measured_i, v.measured_lra, v.target_i
            )
        })
        .unwrap_or_else(|| "单遍实时响度均衡（桌面端全场景生效）".into());

    let ps = &app.rust_core.proxy_stats;
    let rows: [(&str, String); 8] = [
        (
            "视频轨道",
            format!(
                "{}x{} @ {:.2}fps, {}",
                s.video_width, s.video_height, s.fps, s.video_codec
            ),
        ),
        ("硬件解码 / 色彩", format!("{} · {}", s.hwdec_current, s.hdr_mode)),
        ("音频轨道", format!("{} · Stereo 48kHz", s.audio_codec)),
        ("视频码率", format!("{:.1} Mbps", s.bitrate_kbps / 1000.0)),
        ("音量均衡链", format!("@pilinara_norm ({}) · {}", s.norm_mode.title(), vol_meta_desc)),
        (
            "音量增益链",
            if s.volume_pct > 100.0 {
                format!("{:.0}% (alimiter 软限幅生效)", s.volume_pct)
            } else {
                format!("{:.0}% (原生直通)", s.volume_pct)
            },
        ),
        (
            "Rust 多 CDN 代理",
            format!(
                "127.0.0.1:{} · 活跃流 {} · 缓存命中 {} · 故障切换 {}",
                app.rust_core.proxy_port, ps.active_streams, ps.cache_hits, ps.failovers
            ),
        ),
        (
            "libmpv 内核",
            if s.available {
                s.dll_path.clone().unwrap_or_else(|| "已加载".into())
            } else {
                s.error.clone().unwrap_or_else(|| "未加载".into())
            },
        ),
    ];

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .children(rows.into_iter().map(|(k, v)| {
            miuix_card(t)
                .p(px(12.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(div().text_size(px(11.0)).text_color(t.text_muted).child(k))
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_size(px(11.5))
                        .text_color(t.text_primary)
                        .child(v),
                )
        }))
}
