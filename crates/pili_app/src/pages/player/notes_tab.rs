use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::components::miuix::miuix_card;
use crate::state::{format_time, InputTarget, PiliApp};

/// M5-C Player Inspector Tab: Official AI Summary + Timestamped Notes + External/CC Subtitles.
pub(super) fn render_notes_ai_tab(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let cur_bvid = app.current_bvid.clone().unwrap_or_default();
    let video_notes: Vec<(usize, f64, String)> = app
        .video_notes
        .iter()
        .enumerate()
        .filter(|(_, n)| cur_bvid.is_empty() || n.bvid == cur_bvid)
        .map(|(i, n)| (i, n.timestamp_sec, n.content.clone()))
        .collect();
    let focused = app.input_target == InputTarget::NoteCompose;
    let draft = app.note_draft.clone();
    let marked = app.note_marked_text.clone();
    let has_text = !draft.is_empty() || !marked.is_empty();
    let entity = cx.entity();
    let focus_handle = app.focus_handle.clone();

    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        // 1. Official Bilibili AI Summary Card
        .child(
            miuix_card(t)
                .p(px(12.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child("✦ 官方 AI 视频总结"),
                        )
                        .child(
                            div()
                                .id("btn-fetch-ai-sum")
                                .h(px(26.0))
                                .px(px(10.0))
                                .rounded(px(8.0))
                                .bg(t.nav_active_bg)
                                .hover(|s| s.opacity(0.85))
                                .flex()
                                .items_center()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.nav_active_fg)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.load_ai_summary_for_current(cx);
                                }))
                                .child(if app.ai_summary_loading {
                                    "生成中..."
                                } else {
                                    "获取总结"
                                }),
                        ),
                )
                .when_some(app.ai_summary_error.clone(), |d, err| {
                    d.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(t.text_muted)
                            .child(err),
                    )
                })
                .when_some(app.ai_summary.clone(), |d, ai| {
                    d.child(
                        div()
                            .text_size(px(12.0))
                            .line_height(px(18.0))
                            .text_color(t.text_secondary)
                            .child(ai.summary),
                    )
                    .children(ai.outline.into_iter().enumerate().map(|(pi, part)| {
                        let ts = part.timestamp_sec;
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .pt(px(4.0))
                            .child(
                                div()
                                    .id(SharedString::from(format!("ai-part-{pi}")))
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.mpv.seek_absolute(ts);
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .px(px(6.0))
                                            .py(px(1.5))
                                            .rounded(px(5.0))
                                            .bg(t.accent_blue_soft)
                                            .font_family(t.font_mono)
                                            .text_size(px(10.0))
                                            .text_color(t.accent_blue)
                                            .child(format_time(ts)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(t.text_primary)
                                            .child(part.title),
                                    ),
                            )
                            .children(part.points.into_iter().enumerate().map(|(si, (sts, content))| {
                                div()
                                    .id(SharedString::from(format!("ai-pt-{pi}-{si}")))
                                    .pl(px(10.0))
                                    .flex()
                                    .items_start()
                                    .gap(px(6.0))
                                    .cursor_pointer()
                                    .hover(|s| s.text_color(t.accent_blue))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.mpv.seek_absolute(sts);
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .font_family(t.font_mono)
                                            .text_size(px(10.0))
                                            .text_color(t.text_muted)
                                            .child(format_time(sts)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .text_size(px(11.5))
                                            .text_color(t.text_secondary)
                                            .child(content),
                                    )
                            }))
                    }))
                }),
        )
        // 2. External & Official CC Subtitles Card
        .child(
            miuix_card(t)
                .p(px(12.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child("CC 字幕与外挂轨道"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .id("sub-load-official")
                                        .h(px(24.0))
                                        .px(px(8.0))
                                        .rounded(px(7.0))
                                        .bg(t.bg_elevated)
                                        .hover(|s| s.bg(t.bg_card_hover))
                                        .flex()
                                        .items_center()
                                        .text_size(px(10.5))
                                        .text_color(t.text_secondary)
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.load_official_subtitle_tracks(cx);
                                        }))
                                        .child("检测CC"),
                                )
                                .child(
                                    div()
                                        .id("sub-load-local")
                                        .h(px(24.0))
                                        .px(px(8.0))
                                        .rounded(px(7.0))
                                        .bg(t.bg_elevated)
                                        .hover(|s| s.bg(t.bg_card_hover))
                                        .flex()
                                        .items_center()
                                        .text_size(px(10.5))
                                        .text_color(t.text_secondary)
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.open_external_subtitle_dialog(cx);
                                        }))
                                        .child("导入本地"),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_family(t.font_mono)
                                .text_size(px(11.0))
                                .text_color(t.text_muted)
                                .child(format!("字幕延迟：{:+.1}s", app.mpv_snap.sub_delay_sec)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(sub_mini_btn("sub-m05", "-0.5s", t, cx.listener(|this, _, _, cx| {
                                    this.adjust_sub_delay(-0.5, cx);
                                })))
                                .child(sub_mini_btn("sub-p05", "+0.5s", t, cx.listener(|this, _, _, cx| {
                                    this.adjust_sub_delay(0.5, cx);
                                })))
                                .child(sub_mini_btn("sub-clr", "关闭", t, cx.listener(|this, _, _, cx| {
                                    this.mpv.clear_subtitles();
                                    this.mpv_snap.sub_delay_sec = 0.0;
                                    this.show_toast("已卸载字幕轨道", cx);
                                }))),
                        ),
                )
                .children(app.subtitle_tracks.iter().enumerate().map(|(i, sub)| {
                    div()
                        .p(px(8.0))
                        .rounded(px(9.0))
                        .bg(t.bg_elevated)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(t.text_primary)
                                .child(sub.lan_doc.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(sub_mini_btn(
                                    SharedString::from(format!("sub-use-{i}")),
                                    "挂载",
                                    t,
                                    cx.listener(move |this, _, _, cx| {
                                        this.apply_official_subtitle(i, cx);
                                    }),
                                ))
                                .child(sub_mini_btn(
                                    SharedString::from(format!("sub-srt-{i}")),
                                    "SRT",
                                    t,
                                    cx.listener(move |this, _, _, cx| {
                                        this.export_official_subtitle(i, false, cx);
                                    }),
                                ))
                                .child(sub_mini_btn(
                                    SharedString::from(format!("sub-vtt-{i}")),
                                    "VTT",
                                    t,
                                    cx.listener(move |this, _, _, cx| {
                                        this.export_official_subtitle(i, true, cx);
                                    }),
                                )),
                        )
                })),
        )
        // 3. Timestamped Notes Editor & List
        .child(
            miuix_card(t)
                .p(px(12.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(format!("✎ 时间戳笔记（{}）", video_notes.len())),
                )
                .child(
                    div()
                        .id("note-input-box")
                        .relative()
                        .h(px(34.0))
                        .px(px(10.0))
                        .rounded(px(10.0))
                        .bg(t.bg_elevated)
                        .border_1()
                        .border_color(if focused {
                            t.accent_blue
                        } else {
                            t.border_subtle
                        })
                        .flex()
                        .items_center()
                        .justify_between()
                        .cursor_text()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.input_target = InputTarget::NoteCompose;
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
                                .text_size(px(11.5))
                                .text_color(if has_text {
                                    t.text_primary
                                } else {
                                    t.text_muted
                                })
                                .child(if has_text {
                                    format!("{draft}{marked}")
                                } else {
                                    format!(
                                        "记录 @ {} 的笔记（Enter 保存）",
                                        format_time(app.effective_pos_dur().0)
                                    )
                                }),
                        )
                        .child(
                            div()
                                .id("note-save-btn")
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded(px(6.0))
                                .bg(t.accent_blue)
                                .text_size(px(10.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xFFFFFF))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.add_video_note_current(cx);
                                }))
                                .child("保存"),
                        ),
                )
                .children(video_notes.into_iter().map(|(orig_idx, ts, content)| {
                    div()
                        .p(px(8.0))
                        .rounded(px(9.0))
                        .bg(t.bg_elevated.opacity(0.75))
                        .flex()
                        .items_start()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id(SharedString::from(format!("note-jump-{orig_idx}")))
                                .flex_1()
                                .flex()
                                .items_start()
                                .gap(px(6.0))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.mpv.seek_absolute(ts);
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .px(px(5.0))
                                        .py(px(1.0))
                                        .rounded(px(5.0))
                                        .bg(t.accent_blue_soft)
                                        .font_family(t.font_mono)
                                        .text_size(px(10.0))
                                        .text_color(t.accent_blue)
                                        .child(format_time(ts)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .text_size(px(11.5))
                                        .text_color(t.text_primary)
                                        .child(content),
                                ),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("note-del-{orig_idx}")))
                                .text_size(px(12.0))
                                .text_color(t.text_muted)
                                .hover(|s| s.text_color(t.accent_pink))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.delete_video_note(orig_idx, cx);
                                }))
                                .child("×"),
                        )
                })),
        )
}

fn sub_mini_btn(
    id: impl Into<ElementId>,
    label: &'static str,
    t: &crate::theme::MiuixTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(22.0))
        .px(px(7.0))
        .rounded(px(6.0))
        .bg(t.bg_card)
        .border_1()
        .border_color(t.border_subtle)
        .hover(|s| s.border_color(t.accent_blue))
        .flex()
        .items_center()
        .text_size(px(10.0))
        .text_color(t.text_secondary)
        .cursor_pointer()
        .on_click(on_click)
        .child(label)
}
