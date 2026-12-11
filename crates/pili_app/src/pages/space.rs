use gpui::prelude::FluentBuilder;
use gpui::*;
use pili_bili::format_count;

use crate::components::miuix::{glass_pill, miuix_card};
use crate::state::{InputTarget, PiliApp};

/// Dedicated UP Creator Space Page (Profile Hero, Follow, In-Space Video Search & Paginated Grid).
pub fn render_up_space_page(
    app: &PiliApp,
    window: &Window,
    cx: &mut Context<PiliApp>,
) -> impl IntoElement {
    let t = &app.theme;
    let cols = app.adaptive_grid_cols(window, false);
    let prof = app.up_space_profile.as_ref();
    let focused = app.input_target == InputTarget::UpSearch;
    let draft = app.up_space_search.clone();
    let marked = app.up_space_marked.clone();
    let has_text = !draft.is_empty() || !marked.is_empty();
    let entity = cx.entity();
    let focus_handle = app.focus_handle.clone();
    let mid = prof.map(|p| p.mid).unwrap_or(0);

    div()
        .id("up-space-scroll")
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
        // UP Hero Header Card
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(16.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(14.0))
                        .child({
                            let avatar = prof.and_then(|p| app.cover_cache.get(&p.face).cloned());
                            div()
                                .w(px(64.0))
                                .h(px(64.0))
                                .flex_shrink_0()
                                .rounded_full()
                                .overflow_hidden()
                                .bg(linear_gradient(
                                    135.0,
                                    linear_color_stop(t.accent_blue, 0.0),
                                    linear_color_stop(t.accent_cyan, 1.0),
                                ))
                                .border_2()
                                .border_color(t.accent_blue)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(match avatar {
                                    Some(av) => img(av)
                                        .w_full()
                                        .h_full()
                                        .object_fit(ObjectFit::Cover)
                                        .into_any_element(),
                                    None => div()
                                        .text_size(px(20.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xFFFFFF))
                                        .child("UP")
                                        .into_any_element(),
                                })
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_size(px(18.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(t.text_primary)
                                                .child(
                                                    prof.map(|p| p.uname.clone())
                                                        .unwrap_or_else(|| "正在加载 UP 主信息...".into()),
                                                ),
                                        )
                                        .when_some(prof, |el, p| {
                                            el.child(
                                                div()
                                                    .px(px(6.0))
                                                    .py(px(1.5))
                                                    .rounded(px(6.0))
                                                    .bg(t.accent_blue_soft)
                                                    .font_family(t.font_mono)
                                                    .text_size(px(10.5))
                                                    .text_color(t.accent_blue)
                                                    .child(format!("LV{}", p.level)),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(t.text_secondary)
                                        .child(
                                            prof.filter(|p| !p.sign.is_empty())
                                                .map(|p| p.sign.clone())
                                                .unwrap_or_else(|| "这个人很懒，什么简介都没有写~".into()),
                                        ),
                                )
                                .when_some(prof, |el, p| {
                                    el.child(
                                        div()
                                            .font_family(t.font_mono)
                                            .text_size(px(11.5))
                                            .text_color(t.text_muted)
                                            .child(format!(
                                                "粉丝 {}  ·  关注 {}  ·  投稿 {}  ·  UID {}",
                                                format_count(p.fans),
                                                format_count(p.following),
                                                p.archive_count,
                                                p.mid
                                            )),
                                    )
                                }),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("up-space-follow")
                                .h(px(36.0))
                                .px(px(16.0))
                                .rounded(px(12.0))
                                .bg(if prof.map(|p| p.is_following).unwrap_or(false) {
                                    t.bg_elevated
                                } else {
                                    t.accent_blue
                                })
                                .hover(|s| s.opacity(0.9))
                                .flex()
                                .items_center()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if prof.map(|p| p.is_following).unwrap_or(false) {
                                    t.text_secondary
                                } else {
                                    rgb(0xFFFFFF).into()
                                })
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_up_space_follow(cx);
                                }))
                                .child(if prof.map(|p| p.is_following).unwrap_or(false) {
                                    "已关注"
                                } else {
                                    "+ 关注"
                                }),
                        ),
                ),
        )
        // Search within UP's videos bar (Native Chinese IME!)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(14.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(format!("TA 的投稿视频（已加载 {} 条）", app.up_space_cards.len())),
                )
                .child(
                    div()
                        .id("up-search-box")
                        .relative()
                        .w(px(290.0))
                        .h(px(34.0))
                        .px(px(10.0))
                        .rounded(px(11.0))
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
                            this.input_target = InputTarget::UpSearch;
                            window.focus(&this.focus_handle);
                            cx.notify();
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
                                .gap(px(5.0))
                                .text_size(px(12.0))
                                .child("🔍")
                                .child(if has_text {
                                    div()
                                        .flex()
                                        .items_center()
                                        .text_color(t.text_primary)
                                        .child(draft)
                                        .when(!marked.is_empty(), |m| {
                                            m.child(div().text_color(t.accent_cyan).child(marked))
                                        })
                                        .into_any_element()
                                } else {
                                    div()
                                        .text_color(t.text_muted)
                                        .child("搜索该 UP 主投稿（Enter）...")
                                        .into_any_element()
                                }),
                        )
                        .child(
                            div()
                                .id("up-search-go")
                                .px(px(8.0))
                                .py(px(2.5))
                                .rounded(px(7.0))
                                .bg(t.accent_blue)
                                .text_size(px(11.0))
                                .text_color(rgb(0xFFFFFF))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if mid > 0 {
                                        this.load_up_space_videos(mid, false, cx);
                                    }
                                }))
                                .child("搜"),
                        ),
                ),
        )
        // Video grid
        .child(
            div()
                .w_full()
                .grid()
                .grid_cols(cols)
                .gap(px(16.0))
                .children(app.up_space_cards.iter().enumerate().map(|(idx, card)| {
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
                        .id(SharedString::from(format!("up-vid-{idx}")))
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
                                .child(card.views_text.clone())
                                .child("·")
                                .child(card.date_text.clone()),
                        )
                })),
        )
        .when(app.up_space_has_more && mid > 0, |d| {
            d.child(
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .id("btn-up-more")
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
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.load_up_space_videos(mid, true, cx);
                            }))
                            .child(if app.up_space_loading {
                                "↻ 加载中..."
                            } else {
                                "加载更多投稿 ↓"
                            }),
                    ),
            )
        })
}
