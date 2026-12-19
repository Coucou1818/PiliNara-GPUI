use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::components::miuix::miuix_card;
use crate::state::{format_bytes_mb, DownloadPhase, PiliApp};

/// Multi-Thread Multi-CDN Downloader & Pure-Rust Zero-Reencode Lossless MP4 Export Center.
pub fn render_download_page(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let dir_str = app.download_dir.display().to_string();
    let dir_for_btn = app.download_dir.clone();

    div()
        .id("download-center-scroll")
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_y_scroll()
        .px(px(22.0))
        .pb(px(28.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        // Hero Banner
        .child(
            miuix_card(t)
                .px(px(16.0))
                .py(px(10.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(t.text_secondary)
                        .child("全局下载限速（pili_core 令牌桶实时生效）"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .children(
                            [(0u64, "不限速"), (2048, "2 MB/s"), (5120, "5 MB/s"), (10240, "10 MB/s"), (20480, "20 MB/s")]
                                .into_iter()
                                .map(|(kbps, label)| {
                                    let active = app.download_limit_kbps == kbps;
                                    div()
                                        .id(SharedString::from(format!("dl-lim-{kbps}")))
                                        .h(px(28.0))
                                        .px(px(10.0))
                                        .rounded(px(9.0))
                                        .bg(if active { t.nav_active_bg } else { t.bg_elevated })
                                        .border_1()
                                        .border_color(if active {
                                            t.accent_blue.opacity(0.55)
                                        } else {
                                            t.border_subtle
                                        })
                                        .flex()
                                        .items_center()
                                        .font_family(t.font_mono)
                                        .text_size(px(11.0))
                                        .text_color(if active {
                                            t.nav_active_fg
                                        } else {
                                            t.text_secondary
                                        })
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_download_limit_kbps(kbps, cx);
                                        }))
                                        .child(label)
                                }),
                        ),
                ),
        )
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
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
                                        .text_size(px(17.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(t.text_primary)
                                        .child("离线缓存与无损 MP4 导出中心"),
                                )
                                .child(
                                    div()
                                        .px(px(8.0))
                                        .py(px(2.0))
                                        .rounded(px(6.0))
                                        .bg(t.accent_blue_soft)
                                        .font_family(t.font_mono)
                                        .text_size(px(10.5))
                                        .text_color(t.accent_blue)
                                        .child("pili_core::downloader + mp4_muxer"),
                                ),
                        )
                        .child(
                            div()
                                .font_family(t.font_mono)
                                .text_size(px(11.5))
                                .text_color(t.text_muted)
                                .child(format!("输出目录：{dir_str}")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("dl-split-play")
                                .h(px(34.0))
                                .px(px(13.0))
                                .rounded(px(10.0))
                                .bg(t.bg_elevated)
                                .border_1()
                                .border_color(t.border_subtle)
                                .hover(|s| s.bg(t.bg_card_hover))
                                .flex()
                                .items_center()
                                .text_size(px(12.0))
                                .text_color(t.text_primary)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_offline_split_track_dialog(cx);
                                }))
                                .child("▶ 离线分轨播放"),
                        )
                        .child(
                            div()
                                .id("dl-refresh-local")
                                .h(px(34.0))
                                .px(px(13.0))
                                .rounded(px(10.0))
                                .bg(t.bg_elevated)
                                .border_1()
                                .border_color(t.border_subtle)
                                .hover(|s| s.bg(t.bg_card_hover))
                                .flex()
                                .items_center()
                                .text_size(px(12.0))
                                .text_color(t.text_primary)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.refresh_local_exports();
                                    cx.notify();
                                }))
                                .child("↻ 刷新列表"),
                        )
                        .child(
                            div()
                                .id("dl-open-folder")
                                .h(px(34.0))
                                .px(px(14.0))
                                .rounded(px(10.0))
                                .bg(t.accent_blue)
                                .hover(|s| s.bg(rgb(0x3B8BFF)))
                                .flex()
                                .items_center()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xFFFFFF))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, _| {
                                    this.open_folder_in_explorer(&dir_for_btn, false);
                                }))
                                .child("📂 打开导出目录"),
                        ),
                ),
        )
        // Active / Recent Rust Download + Remux Jobs
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .px(px(4.0))
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(format!("下载与封装任务 ({})", app.download_jobs.len())),
                )
                .when(app.download_jobs.is_empty(), |d| {
                    d.child(
                        miuix_card(t)
                            .p(px(18.0))
                            .text_size(px(12.5))
                            .text_color(t.text_muted)
                            .child("暂无进行中的任务。打开任意 B 站视频后，在右侧简介区点击「↓ 缓存为无损 MP4」即可使用 Rust 多线程并发下载并自动封装！"),
                    )
                })
                .children(app.download_jobs.iter().map(|job| {
                    let job_id = job.id;
                    let total = job.video_total + job.audio_total;
                    let done = job.video_downloaded + job.audio_downloaded;
                    let ratio: f32 = match &job.phase {
                        DownloadPhase::Done { .. } => 1.0,
                        DownloadPhase::Muxing => 0.98,
                        _ if total > 0 => (done as f64 / total as f64).clamp(0.0, 1.0) as f32,
                        _ => 0.05,
                    };
                    let speed_mb = job.speed_bps as f64 / (1024.0 * 1024.0);
                    let status_line: String = match &job.phase {
                        DownloadPhase::Downloading => format!(
                            "多线程并发拉取中 · {} / {} · {:.2} MB/s",
                            format_bytes_mb(done),
                            if total > 0 {
                                format_bytes_mb(total)
                            } else {
                                "计算中".into()
                            },
                            speed_mb
                        ),
                        DownloadPhase::Muxing => {
                            "⚡ 分片下载完毕，正在纯 Rust 零重编码封装标准 MP4...".into()
                        }
                        DownloadPhase::Done {
                            size_bytes,
                            duration_ms,
                        } => format!(
                            "✓ 无损 MP4 封装完成 · {} · 封装耗时 {}ms",
                            format_bytes_mb(*size_bytes),
                            duration_ms
                        ),
                        DownloadPhase::Failed(err) => format!("✕ 失败：{err}"),
                        DownloadPhase::Cancelled => "已取消".into(),
                    };
                    let out_path_play = job.output_mp4.clone();
                    let out_path_dir = job.output_mp4.clone();
                    let is_done = matches!(job.phase, DownloadPhase::Done { .. });
                    let is_running = matches!(job.phase, DownloadPhase::Downloading);
                    let thumb = app.cover_cache.get(&job.cover_url).cloned();

                    miuix_card(t)
                        .p(px(16.0))
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(12.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .overflow_hidden()
                                        .flex()
                                        .items_center()
                                        .gap(px(12.0))
                                        .when_some(thumb, |row, img_arc| {
                                            row.child(
                                                div()
                                                    .w(px(74.0))
                                                    .h(px(46.0))
                                                    .rounded(px(8.0))
                                                    .overflow_hidden()
                                                    .bg(t.bg_elevated)
                                                    .child(
                                                        img(img_arc)
                                                            .w_full()
                                                            .h_full()
                                                            .object_fit(ObjectFit::Cover),
                                                    ),
                                            )
                                        })
                                        .child(
                                            div()
                                                .flex_1()
                                                .overflow_hidden()
                                                .flex()
                                                .flex_col()
                                                .gap(px(3.0))
                                                .child(
                                                    div()
                                                        .text_size(px(13.5))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(t.text_primary)
                                                        .child(job.title.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .font_family(t.font_mono)
                                                        .text_size(px(11.0))
                                                        .text_color(t.text_muted)
                                                        .child(format!(
                                                            "{} · {} · {}",
                                                            job.bvid, job.quality_label, status_line
                                                        )),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .when(is_done, |row| {
                                            row.child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "dl-play-{job_id}"
                                                    )))
                                                    .px(px(11.0))
                                                    .py(px(6.0))
                                                    .rounded(px(9.0))
                                                    .bg(t.accent_blue)
                                                    .text_size(px(11.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(0xFFFFFF))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.play_local_path(&out_path_play, cx);
                                                    }))
                                                    .child("▶ 播放"),
                                            )
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "dl-reveal-{job_id}"
                                                    )))
                                                    .px(px(10.0))
                                                    .py(px(6.0))
                                                    .rounded(px(9.0))
                                                    .bg(t.bg_elevated)
                                                    .text_size(px(11.5))
                                                    .text_color(t.text_secondary)
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, _| {
                                                        this.open_folder_in_explorer(
                                                            &out_path_dir,
                                                            true,
                                                        );
                                                    }))
                                                    .child("定位"),
                                            )
                                        })
                                        .when(is_running, |row| {
                                            row.child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "dl-cancel-{job_id}"
                                                    )))
                                                    .px(px(10.0))
                                                    .py(px(6.0))
                                                    .rounded(px(9.0))
                                                    .bg(rgba(0xE11D4826))
                                                    .text_size(px(11.5))
                                                    .text_color(rgb(0xFB7185))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.cancel_download_job(job_id, cx);
                                                    }))
                                                    .child("取消"),
                                            )
                                        }),
                                ),
                        )
                        // Miuix cyan-blue gradient progress bar
                        .child(
                            div()
                                .w_full()
                                .h(px(7.0))
                                .rounded(px(4.0))
                                .bg(t.bg_elevated)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .w(relative(ratio))
                                        .h_full()
                                        .rounded(px(4.0))
                                        .bg(linear_gradient(
                                            90.0,
                                            linear_color_stop(t.accent_blue, 0.0),
                                            linear_color_stop(t.accent_cyan, 1.0),
                                        )),
                                ),
                        )
                })),
        )
        // Local Exported MP4 Library (persisted in %USERPROFILE%\Videos\PiliNara)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .px(px(4.0))
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(format!("已导出的本地 MP4 文件 ({})", app.local_exports.len())),
                )
                .when(app.local_exports.is_empty(), |d| {
                    d.child(
                        miuix_card(t)
                            .p(px(16.0))
                            .text_size(px(12.0))
                            .text_color(t.text_muted)
                            .child("导出目录中暂无 MP4 文件"),
                    )
                })
                .children(app.local_exports.iter().enumerate().map(|(i, file)| {
                    let play_p = file.path.clone();
                    let reveal_p = file.path.clone();
                    miuix_card(t)
                        .id(SharedString::from(format!("local-mp4-{i}")))
                        .px(px(16.0))
                        .py(px(12.0))
                        .hover(|s| s.bg(t.bg_card_hover))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex_1()
                                .overflow_hidden()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(t.text_primary)
                                        .child(file.name.clone()),
                                )
                                .child(
                                    div()
                                        .font_family(t.font_mono)
                                        .text_size(px(11.0))
                                        .text_color(t.text_muted)
                                        .child(format!("{:.1} MB · 无损封装 MP4", file.size_mb)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .id(SharedString::from(format!("local-play-{i}")))
                                        .px(px(12.0))
                                        .py(px(6.0))
                                        .rounded(px(9.0))
                                        .bg(t.accent_blue)
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(0xFFFFFF))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.play_local_path(&play_p, cx);
                                        }))
                                        .child("▶ 立即播放"),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("local-open-{i}")))
                                        .px(px(10.0))
                                        .py(px(6.0))
                                        .rounded(px(9.0))
                                        .bg(t.bg_elevated)
                                        .text_size(px(12.0))
                                        .text_color(t.text_secondary)
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, _| {
                                            this.open_folder_in_explorer(&reveal_p, true);
                                        }))
                                        .child("📂 定位"),
                                ),
                        )
                })),
        )
}
