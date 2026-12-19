use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::state::{CardContextMenu, PiliApp};

/// Floating Right-Click Context Menu for video cards across Home / Dynamic / Library / Space.
pub fn render_context_menu(
    app: &PiliApp,
    menu: &CardContextMenu,
    window: &Window,
    cx: &mut Context<PiliApp>,
) -> impl IntoElement {
    let t = &app.theme;
    let vw: f32 = window.viewport_size().width.into();
    let vh: f32 = window.viewport_size().height.into();
    let x = menu.x.clamp(12.0, (vw - 230.0).max(12.0));
    let y = menu.y.clamp(56.0, (vh - 250.0).max(56.0));

    let bvid_play = menu.bvid.clone();
    let cid_play = menu.cid;
    let bvid_wl = menu.bvid.clone();
    let bvid_copy = menu.bvid.clone();
    let up_mid = menu.up_mid;
    let up_name = menu.up_name.to_string();

    div()
        .id("ctx-menu-backdrop")
        .absolute()
        .inset_0()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.context_menu = None;
                cx.notify();
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|this, _, _, cx| {
                this.context_menu = None;
                cx.notify();
            }),
        )
        .child(
            div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(216.0))
                .p(px(7.0))
                .rounded(px(16.0))
                .bg(if t.is_dark {
                    rgba(0x181C26F6)
                } else {
                    rgba(0xFFFFFFF8)
                })
                .border_1()
                .border_color(t.border_glass)
                .shadow_2xl()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .px(px(10.0))
                        .py(px(5.0))
                        .max_h(px(26.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_muted)
                        .child(menu.title.clone()),
                )
                .child(div().w_full().h(px(1.0)).mb(px(2.0)).bg(t.border_subtle))
                .child(ctx_row("ctx-play", "▶", "立即加速播放", t, cx.listener(move |this, _, _, cx| {
                    this.context_menu = None;
                    if !bvid_play.is_empty() {
                        this.open_bili_video_fast(bvid_play.clone(), cid_play, cx);
                    }
                })))
                .child(ctx_row("ctx-wl", "🕒", "加入「稍后再看」", t, cx.listener(move |this, _, _, cx| {
                    if !bvid_wl.is_empty() {
                        this.add_to_watch_later(bvid_wl.clone(), cx);
                    }
                })))
                .child({
                    let bvid_l = menu.bvid.clone();
                    let cid_l = menu.cid;
                    let title_l = menu.title.clone();
                    let up_l = menu.up_name.clone();
                    ctx_row("ctx-listen", "♫", "加入「听视频」队列", t, cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        if !bvid_l.is_empty() {
                            this.enqueue_listen_card(bvid_l.clone(), cid_l, title_l.clone(), up_l.clone(), up_mid, cx);
                        }
                    }))
                })
                .child(ctx_row("ctx-copy", "📋", "复制 BV 号与链接", t, cx.listener(move |this, _, _, cx| {
                    this.context_menu = None;
                    if !bvid_copy.is_empty() {
                        let url = format!("https://www.bilibili.com/video/{bvid_copy}");
                        cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
                        this.show_toast(format!("已复制：{url}"), cx);
                    }
                })))
                .when(up_mid > 0, |d| {
                    d.child(ctx_row("ctx-space", "👤", "进入 UP 主个人空间", t, cx.listener(move |this, _, _, cx| {
                        this.open_up_space(up_mid, cx);
                    })))
                })
                .child(div().w_full().h(px(1.0)).my(px(2.0)).bg(t.border_subtle))
                .child(ctx_row(
                    "ctx-block",
                    "🚫",
                    format!("屏蔽「{}」", menu.up_name),
                    t,
                    cx.listener(move |this, _, _, cx| {
                        this.block_up_name(up_name.clone(), cx);
                    }),
                )),
        )
}

fn ctx_row(
    id: &'static str,
    icon: &'static str,
    label: impl Into<SharedString>,
    t: &crate::theme::MiuixTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(34.0))
        .px(px(10.0))
        .rounded(px(10.0))
        .hover(|s| s.bg(t.bg_card_hover))
        .flex()
        .items_center()
        .gap(px(9.0))
        .text_size(px(12.5))
        .text_color(t.text_primary)
        .cursor_pointer()
        .on_click(on_click)
        .child(div().text_size(px(13.0)).child(icon))
        .child(label.into())
}

/// Full-Screen Miuix Lightbox for Comment Pictures & Dynamic Draw Images.
pub fn render_lightbox(app: &PiliApp, url: &str, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let img_opt = app.cover_cache.get(url).cloned();

    div()
        .id("lightbox-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x000000C8))
        .flex()
        .items_center()
        .justify_center()
        .p(px(40.0))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.lightbox_url = None;
                cx.notify();
            }),
        )
        .child(
            div()
                .relative()
                .max_w(px(960.0))
                .max_h(px(680.0))
                .p(px(10.0))
                .rounded(px(20.0))
                .bg(t.bg_surface)
                .border_1()
                .border_color(t.border_glass)
                .shadow_2xl()
                .flex()
                .items_center()
                .justify_center()
                .child(match img_opt {
                    Some(h) => img(h)
                        .max_w(px(920.0))
                        .max_h(px(640.0))
                        .rounded(px(14.0))
                        .object_fit(ObjectFit::Contain)
                        .into_any_element(),
                    None => div()
                        .p(px(40.0))
                        .text_size(px(13.0))
                        .text_color(t.text_muted)
                        .child("正在加载原图...")
                        .into_any_element(),
                }),
        )
}

/// Direct Bangumi / PGC Season Detail & Episode Selection Modal (with Follow & Direct PGC Playback!).
pub fn render_bangumi_modal(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let Some(detail) = app.active_bangumi_modal.as_ref() else {
        return div().into_any_element();
    };
    let cover = app.cover_cache.get(&detail.cover).cloned();
    let detail_clone = detail.clone();

    div()
        .id("bangumi-modal-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x0000008C))
        .flex()
        .items_center()
        .justify_center()
        .p(px(32.0))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.active_bangumi_modal = None;
                cx.notify();
            }),
        )
        .child(
            div()
                .w(px(760.0))
                .max_h(px(620.0))
                .p(px(20.0))
                .rounded(px(24.0))
                .bg(t.bg_surface)
                .border_1()
                .border_color(t.border_glass)
                .shadow_2xl()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                // Top: Poster + Title + Rating + Follow + Close
                .child(
                    div()
                        .flex()
                        .gap(px(16.0))
                        .child(
                            div()
                                .w(px(126.0))
                                .h(px(170.0))
                                .flex_shrink_0()
                                .rounded(px(14.0))
                                .overflow_hidden()
                                .bg(t.bg_elevated)
                                .when_some(cover, |d, h| {
                                    d.child(img(h).w_full().h_full().object_fit(ObjectFit::Cover))
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_size(px(19.0))
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(t.text_primary)
                                                        .child(detail.title.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .id("bangumi-modal-close")
                                                        .w(px(28.0))
                                                        .h(px(28.0))
                                                        .rounded(px(9.0))
                                                        .hover(|s| s.bg(t.bg_card_hover))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .text_size(px(15.0))
                                                        .text_color(t.text_secondary)
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.active_bangumi_modal = None;
                                                            cx.notify();
                                                        }))
                                                        .child("×"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .font_family(t.font_mono)
                                                .text_size(px(12.0))
                                                .text_color(t.accent_cyan)
                                                .child(format!(
                                                    "★ {} 分  ·  {}  ·  {}",
                                                    detail.rating, detail.areas, detail.new_ep_desc
                                                )),
                                        )
                                        .child(
                                            div()
                                                .max_h(px(62.0))
                                                .overflow_hidden()
                                                .text_size(px(12.0))
                                                .line_height(px(18.0))
                                                .text_color(t.text_secondary)
                                                .child(detail.evaluate.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(10.0))
                                        .child({
                                            let d_play = detail_clone.clone();
                                            div()
                                                .id("bangumi-play-ep1")
                                                .h(px(36.0))
                                                .px(px(18.0))
                                                .rounded(px(12.0))
                                                .bg(t.accent_blue)
                                                .hover(|s| s.opacity(0.9))
                                                .flex()
                                                .items_center()
                                                .text_size(px(12.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(0xFFFFFF))
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.play_bangumi_episode(d_play.clone(), 0, cx);
                                                }))
                                                .child("▶ 立即播放正片")
                                        })
                                        .child(
                                            div()
                                                .id("bangumi-follow-btn")
                                                .h(px(36.0))
                                                .px(px(16.0))
                                                .rounded(px(12.0))
                                                .bg(if detail.following {
                                                    t.bg_elevated
                                                 } else {
                                                    t.accent_pink.opacity(0.22)
                                                })
                                                .border_1()
                                                .border_color(if detail.following {
                                                    t.border_subtle
                                                } else {
                                                    t.accent_pink
                                                })
                                                .flex()
                                                .items_center()
                                                .text_size(px(12.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(if detail.following {
                                                    t.text_secondary
                                                } else {
                                                    t.accent_pink
                                                })
                                                .cursor_pointer()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.toggle_follow_active_bangumi(cx);
                                                }))
                                                .child(if detail.following {
                                                    "✓ 已追番"
                                                } else {
                                                    "♥ 追番"
                                                }),
                                        ),
                                ),
                        ),
                )
                // Scrollable Episode Grid
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(format!("选集（共 {} 话，点击直达 PGC 剧场）", detail.episodes.len())),
                )
                .child(
                    div()
                        .id("bangumi-ep-scroll")
                        .flex_1()
                        .max_h(px(320.0))
                        .overflow_y_scroll()
                        .grid()
                        .grid_cols(4)
                        .gap(px(8.0))
                        .children(detail.episodes.iter().enumerate().map(|(idx, ep)| {
                            let d_c = detail_clone.clone();
                            div()
                                .id(SharedString::from(format!("pgc-ep-{idx}")))
                                .p(px(10.0))
                                .rounded(px(12.0))
                                .bg(t.bg_card)
                                .border_1()
                                .border_color(t.border_subtle)
                                .hover(|s| s.bg(t.accent_blue_soft).border_color(t.accent_blue))
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.play_bangumi_episode(d_c.clone(), idx, cx);
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .font_family(t.font_mono)
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(t.text_primary)
                                                .child(format!("第{}话", ep.title)),
                                        )
                                        .when(!ep.badge.is_empty(), |el| {
                                            el.child(
                                                div()
                                                    .px(px(5.0))
                                                    .py(px(1.0))
                                                    .rounded(px(5.0))
                                                    .bg(t.accent_pink.opacity(0.22))
                                                    .text_size(px(9.5))
                                                    .text_color(t.accent_pink)
                                                    .child(ep.badge.clone()),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .h(px(16.0))
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_size(px(11.0))
                                        .text_color(t.text_muted)
                                        .child(if ep.long_title.is_empty() {
                                            "正片".into()
                                        } else {
                                            ep.long_title.clone()
                                        }),
                                )
                        })),
                ),
        )
        .into_any_element()
}

/// M5-D WinRT OCR Recognized Text Modal (auto-copied to clipboard).
pub fn render_ocr_modal(app: &PiliApp, text: &str, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let copy_txt = text.to_string();
    div()
        .id("ocr-modal-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x0000007C))
        .flex()
        .items_center()
        .justify_center()
        .p(px(32.0))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.ocr_result_text = None;
                cx.notify();
            }),
        )
        .child(
            div()
                .w(px(540.0))
                .max_h(px(420.0))
                .p(px(18.0))
                .rounded(px(20.0))
                .bg(t.bg_surface)
                .border_1()
                .border_color(t.border_glass)
                .shadow_2xl()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(t.text_primary)
                                .child("画面 OCR 文字识别结果（已复制）"),
                        )
                        .child(
                            div()
                                .id("ocr-close-btn")
                                .w(px(26.0))
                                .h(px(26.0))
                                .rounded(px(8.0))
                                .hover(|s| s.bg(t.bg_card_hover))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(t.text_secondary)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.ocr_result_text = None;
                                    cx.notify();
                                }))
                                .child("×"),
                        ),
                )
                .child(
                    div()
                        .id("ocr-text-scroll")
                        .flex_1()
                        .overflow_y_scroll()
                        .p(px(12.0))
                        .rounded(px(12.0))
                        .bg(t.bg_card)
                        .border_1()
                        .border_color(t.border_subtle)
                        .font_family(t.font_mono)
                        .text_size(px(12.5))
                        .line_height(px(20.0))
                        .text_color(t.text_primary)
                        .child(text.to_string()),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .child(
                            div()
                                .id("ocr-recopy-btn")
                                .h(px(32.0))
                                .px(px(14.0))
                                .rounded(px(10.0))
                                .bg(t.accent_blue)
                                .flex()
                                .items_center()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xFFFFFF))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(copy_txt.clone()));
                                    this.show_toast("已重新复制到剪贴板", cx);
                                }))
                                .child("重新复制"),
                        ),
                ),
        )
}
