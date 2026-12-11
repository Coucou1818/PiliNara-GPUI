use gpui::prelude::FluentBuilder;
use gpui::*;
use pili_mpv::AudioNormMode;

use crate::components::miuix::{miuix_card, miuix_switch_animated};
use crate::state::{PiliApp, SettingsCategory};
use crate::theme::{MiuixTheme, ThemeAccent, UpPanelPosition};

/// Settings Center & Rust Acceleration Core Dashboard (1:1 match to Mockup 1).
pub fn render_settings_page(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let categories: [(SettingsCategory, &'static str, &'static str); 7] = [
        (SettingsCategory::Appearance, "◐", "外观与主题"),
        (SettingsCategory::Playback, "▶", "播放与画质"),
        (SettingsCategory::AudioEngine, "♫", "音频引擎"),
        (SettingsCategory::RustCore, "⚙", "Rust 加速核心"),
        (SettingsCategory::DanmakuMask, "▤", "弹幕与防挡"),
        (SettingsCategory::CacheExport, "↓", "缓存与导出"),
        (SettingsCategory::About, "ⓘ", "关于"),
    ];

    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .px(px(16.0))
        .pb(px(16.0))
        .pt(px(4.0))
        .flex()
        .gap(px(18.0))
        // Secondary Settings Category Sidebar (224px, matching Mockup 1)
        .child(
            div()
                .w(px(224.0))
                .flex_shrink_0()
                .h_full()
                .rounded(px(20.0))
                .bg(t.bg_surface)
                .border_1()
                .border_color(t.border_subtle)
                .p(px(14.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .px(px(4.0))
                        .text_size(px(19.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(t.text_primary)
                        .child("设置"),
                )
                // Search settings box
                .child(
                    div()
                        .h(px(34.0))
                        .px(px(10.0))
                        .rounded(px(10.0))
                        .bg(t.bg_card)
                        .border_1()
                        .border_color(t.border_subtle)
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .text_size(px(12.0))
                        .text_color(t.text_muted)
                        .child("🔍")
                        .child("搜索设置..."),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .children(categories.into_iter().map(|(cat, icon, label)| {
                            let active = app.settings_cat == cat;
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
                            let hover_bg = if active {
                                t.accent_blue
                            } else {
                                t.bg_card_hover
                            };
                            div()
                                .id(SharedString::from(format!("set-cat-{label}")))
                                .h(px(40.0))
                                .px(px(12.0))
                                .rounded(px(12.0))
                                .bg(bg)
                                .hover(move |s| s.bg(hover_bg))
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.settings_cat = cat;
                                    cx.notify();
                                }))
                                .child(div().text_size(px(14.0)).text_color(fg).child(icon))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(if active {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(fg)
                                        .child(label),
                                )
                        })),
                ),
        )
        // Right Main Settings Pane
        .child(
            div()
                .id("settings-content-scroll")
                .flex_1()
                .h_full()
                .overflow_y_scroll()
                .pr(px(16.0))
                .pb(px(28.0))
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(match app.settings_cat {
                    SettingsCategory::RustCore => render_rust_core_settings(app, cx).into_any_element(),
                    SettingsCategory::AudioEngine => render_audio_settings(app, cx).into_any_element(),
                    SettingsCategory::Appearance => render_appearance_settings(app, cx).into_any_element(),
                    SettingsCategory::DanmakuMask => render_danmaku_settings(app, cx).into_any_element(),
                    _ => render_rust_core_settings(app, cx).into_any_element(),
                }),
        )
}

fn render_rust_core_settings(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let rc = &app.rust_core;

    div()
        .max_w(px(860.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        // Breadcrumb + Title + Subtitle + Running green pill
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(t.text_muted)
                        .child("设置  ›  Rust 加速核心"),
                )
                .child(
                    div()
                        .text_size(px(24.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(t.text_primary)
                        .child("Rust 加速核心"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(t.text_secondary)
                                .child("基于 Rust 高性能原生核心，加速流媒体拉取、多线程下载与高并发弹幕渲染"),
                        )
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded(px(6.0))
                                .bg(t.accent_green_soft)
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.accent_green)
                                .child("运行中"),
                        ),
                ),
        )
        // Top Hero Telemetry Card (Mockup 1 signature card!)
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .w(px(11.0))
                                        .h(px(11.0))
                                        .rounded_full()
                                        .bg(t.accent_green),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_size(px(15.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(t.text_primary)
                                                .child("Rust 原生核心运行中"),
                                        )
                                        .child(
                                            div()
                                                .font_family(t.font_mono)
                                                .text_size(px(11.5))
                                                .text_color(t.text_muted)
                                                .child(rc.last_probe_msg.clone()),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .id("btn-cdn-probe")
                                .h(px(36.0))
                                .px(px(16.0))
                                .rounded(px(12.0))
                                .bg(t.accent_blue)
                                .hover(|s| s.bg(rgb(0x3B8BFF)))
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xFFFFFF))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.run_cdn_probe(cx);
                                }))
                                .child(if rc.is_probing {
                                    "⚡ 测速中..."
                                } else {
                                    "⚡ 并发测速优选"
                                }),
                        ),
                )
                // 3 Monospace Telemetry Stat Tiles
                .child(
                    div()
                        .w_full()
                        .grid()
                        .grid_cols(3)
                        .gap(px(12.0))
                        .child(
                            div()
                                .id("stat-concurrency")
                                .p(px(14.0))
                                .rounded(px(14.0))
                                .bg(t.bg_elevated)
                                .border_1()
                                .border_color(t.border_subtle)
                                .hover(|s| s.border_color(t.accent_blue))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cycle_concurrency(cx);
                                }))
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(t.text_secondary)
                                        .child("并发拉流（点击切换）"),
                                )
                                .child(
                                    div()
                                        .font_family(t.font_mono)
                                        .text_size(px(20.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(t.text_primary)
                                        .child(format!("{} 线程", rc.concurrency)),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(t.text_muted)
                                        .child("支持 2 / 4 / 6 / 8 线程实时调节"),
                                ),
                        )
                        .child(stat_tile(
                            "当前吞吐",
                            format!("{:.1} MB/s", rc.throughput_mbps),
                            format!(
                                "峰值 {:.1} MB/s · 命中 {} · 切换 {}",
                                rc.peak_throughput_mbps,
                                rc.proxy_stats.cache_hits,
                                rc.proxy_stats.failovers
                            ),
                            t,
                        ))
                        .child(stat_tile(
                            "优选节点",
                            format!("{} 个 · {}ms", rc.preferred_nodes, rc.best_latency_ms),
                            "边缘 CDN 直连",
                            t,
                        )),
                ),
        )
        // Grouped Preference Card 1: 流媒体与下载加速
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .pb(px(10.0))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(14.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child("流媒体与下载加速"),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(t.text_muted)
                                .child("由工作区内置 pili_core 原生驱动，零 FFI 序列化损耗"),
                        ),
                )
                .child(pref_switch_row(
                    "sw-stream-proxy",
                    "⚡",
                    "Rust 多 CDN 并发拉流加速",
                    "智能聚合多路 CDN 节点（自动避让慢速 PCDN），显著减少卡顿与首帧耗时",
                    app.anims.switch_val("sw-stream-proxy", rc.enable_stream_proxy),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.rust_core.enable_stream_proxy = !this.rust_core.enable_stream_proxy;
                        this.anims
                            .set_switch("sw-stream-proxy", this.rust_core.enable_stream_proxy);
                        this.save_settings();
                        cx.notify();
                    }),
                ))
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(pref_switch_row(
                    "sw-downloader",
                    "↓",
                    "Rust 多线程下载与无损导出 MP4",
                    "多路分块并行下载，纯 Rust 零重编码极速封装标准 MP4",
                    app.anims.switch_val("sw-downloader", rc.enable_downloader),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.rust_core.enable_downloader = !this.rust_core.enable_downloader;
                        this.anims
                            .set_switch("sw-downloader", this.rust_core.enable_downloader);
                        cx.notify();
                    }),
                ))
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(pref_switch_row(
                    "sw-danmaku-mask",
                    "🛡",
                    "Rust Pakku 弹幕智能合并与无重叠排轨",
                    "高并发合并刷屏重复弹幕（如 ×18）并锁定独立轨道，彻底消除弹幕堆叠与卡顿",
                    app.anims.switch_val("sw-danmaku-mask", rc.enable_danmaku_mask),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_danmaku_merge(cx);
                    }),
                ))
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(pref_switch_row(
                    "sw-live-danmaku",
                    "◉",
                    "Rust 直播间高并发弹幕引擎",
                    "后台 Rust 线程处理 Brotli/Zlib 解压、噪音过滤与自动重连",
                    app.anims.switch_val("sw-live-danmaku", rc.enable_live_danmaku),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.rust_core.enable_live_danmaku = !this.rust_core.enable_live_danmaku;
                        this.anims
                            .set_switch("sw-live-danmaku", this.rust_core.enable_live_danmaku);
                        cx.notify();
                    }),
                )),
        )
        // Grouped Preference Card 2: 渲染与同步
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .pb(px(10.0))
                        .text_size(px(14.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child("渲染与同步"),
                )
                .child(pref_switch_row(
                    "sw-tearfree",
                    "▣",
                    "4K 硬解防撕裂 + HDR/杜比视界自动映射",
                    "D3D11VA 硬解配合 libplacebo BT.2390 色调映射，彻底解决杜比视界偏紫与过曝",
                    app.anims.switch_val("sw-tearfree", rc.enable_tearfree_d3d11),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.rust_core.enable_tearfree_d3d11 = !this.rust_core.enable_tearfree_d3d11;
                        this.anims
                            .set_switch("sw-tearfree", this.rust_core.enable_tearfree_d3d11);
                        cx.notify();
                    }),
                ))
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(
                    div()
                        .py(px(12.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.0))
                                .child(
                                    div()
                                        .w(px(32.0))
                                        .h(px(32.0))
                                        .rounded(px(9.0))
                                        .bg(t.bg_elevated)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(14.0))
                                        .text_color(t.text_secondary)
                                        .child("♫"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_size(px(13.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(t.text_primary)
                                                .child("音频均衡预设"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(t.text_muted)
                                                .child("动态音量均衡与频段补偿（修改后对活跃播放器实时热生效）"),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .id("btn-cycle-norm-preset")
                                .h(px(34.0))
                                .px(px(14.0))
                                .rounded(px(10.0))
                                .bg(t.bg_elevated)
                                .border_1()
                                .border_color(t.border_subtle)
                                .hover(|s| s.bg(t.bg_card_hover).border_color(t.accent_blue))
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_size(px(12.5))
                                .text_color(t.text_primary)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let next = match this.mpv_snap.norm_mode {
                                        AudioNormMode::DynaudnormBoost => AudioNormMode::Dynaudnorm,
                                        AudioNormMode::Dynaudnorm => AudioNormMode::Loudnorm,
                                        AudioNormMode::Loudnorm => AudioNormMode::Disable,
                                        _ => AudioNormMode::DynaudnormBoost,
                                    };
                                    this.set_audio_norm(next, cx);
                                }))
                                .child(app.mpv_snap.norm_mode.title())
                                .child("›"),
                        ),
                ),
        )
}

fn render_audio_settings(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let modes = [
        (
            AudioNormMode::DynaudnormBoost,
            "动态响度增强（推荐）",
            "dynaudnorm=f=150:g=7:p=0.9:m=15:s=12 · 快速拉升低音片段，观影人声清晰",
        ),
        (
            AudioNormMode::Dynaudnorm,
            "预设 dynaudnorm",
            "dynaudnorm=g=5:f=250:r=0.9:p=0.5 · 均衡柔和，适合长视频与播客",
        ),
        (
            AudioNormMode::Loudnorm,
            "预设 loudnorm",
            "loudnorm=I=-16:LRA=11:TP=-1.5 · EBU R128 广播级精准响度归一",
        ),
        (AudioNormMode::Disable, "禁用", "保持原始音频直通，不做响度压缩"),
    ];

    div()
        .max_w(px(860.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(
            div()
                .text_size(px(24.0))
                .font_weight(FontWeight::BOLD)
                .text_color(t.text_primary)
                .child("音频引擎与响度均衡"),
        )
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .children(modes.into_iter().map(|(m, title, desc)| {
                    let active = app.mpv_snap.norm_mode == m;
                    div()
                        .id(SharedString::from(format!("aud-set-{title}")))
                        .p(px(14.0))
                        .rounded(px(14.0))
                        .bg(if active {
                            t.accent_blue_soft
                        } else {
                            t.bg_elevated
                        })
                        .border_1()
                        .border_color(if active {
                            t.accent_blue
                        } else {
                            t.border_subtle
                        })
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_between()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_audio_norm(m.clone(), cx);
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(t.text_primary)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .font_family(t.font_mono)
                                        .text_size(px(11.0))
                                        .text_color(t.text_muted)
                                        .child(desc),
                                ),
                        )
                        .when(active, |d| {
                            d.child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(t.accent_blue)
                                    .child("✓"),
                            )
                        })
                })),
        )
}

fn render_appearance_settings(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let current_accent = t.accent;

    div()
        .max_w(px(860.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(t.text_muted)
                        .child("设置  ›  外观与主题选色"),
                )
                .child(
                    div()
                        .text_size(px(24.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(t.text_primary)
                        .child("外观与 Miuix / BiliPai 主题"),
                ),
        )
        // BiliPai 12-Color Accent Theme Picker Card!
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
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
                                        .child("主题选色（12 款精选配色 · 实时全局生效）"),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(t.text_muted)
                                        .child("灵感源自 BiliPai 液态配色与 HyperOS Miuix，自动保存至本地配置"),
                                ),
                        )
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded(px(9.0))
                                .bg(t.accent_blue_soft)
                                .border_1()
                                .border_color(t.accent_blue)
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.accent_blue)
                                .child(format!("当前：{}", current_accent.name())),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .grid()
                        .grid_cols(6)
                        .gap(px(10.0))
                        .children(ThemeAccent::ALL.into_iter().map(|acc| {
                            let active = acc == current_accent;
                            let primary: Hsla = rgb(acc.primary_hex()).into();
                            let secondary: Hsla = rgb(acc.secondary_hex()).into();
                            div()
                                .id(SharedString::from(format!("accent-{}", acc.name())))
                                .py(px(10.0))
                                .px(px(8.0))
                                .rounded(px(14.0))
                                .bg(if active {
                                    primary.opacity(0.16)
                                } else {
                                    t.bg_elevated
                                })
                                .border_1()
                                .border_color(if active {
                                    primary
                                } else {
                                    t.border_subtle
                                })
                                .hover(|s| s.bg(t.bg_card_hover).border_color(primary))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(7.0))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_theme_accent(acc, cx);
                                }))
                                .child(
                                    div()
                                        .w(px(32.0))
                                        .h(px(32.0))
                                        .rounded_full()
                                        .bg(linear_gradient(
                                            135.0,
                                            linear_color_stop(primary, 0.0),
                                            linear_color_stop(secondary, 1.0),
                                        ))
                                        .border_2()
                                        .border_color(if active {
                                            rgb(0xFFFFFF).into()
                                        } else {
                                            Hsla::transparent_black()
                                        })
                                        .shadow_sm()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .when(active, |d| {
                                            d.text_size(px(14.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(0xFFFFFF))
                                                .child("✓")
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .font_weight(if active {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(if active {
                                            t.text_primary
                                        } else {
                                            t.text_secondary
                                        })
                                        .child(acc.name()),
                                )
                        })),
                ),
        )
        // Dynamic Page UP Selector Dock Position Card (Top / Left / Right, PiliNara style)
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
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
                                        .child("动态页 UP 主选择栏位置"),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(t.text_muted)
                                        .child("支持上方横幅、左侧栏、右侧栏三向停靠，亦可直接在动态页顶部一键切换"),
                                ),
                        )
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded(px(9.0))
                                .bg(t.accent_blue_soft)
                                .border_1()
                                .border_color(t.accent_blue)
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.accent_blue)
                                .child(format!("当前：{}", app.dynamic_up_panel_pos.label())),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .grid()
                        .grid_cols(3)
                        .gap(px(12.0))
                        .children(UpPanelPosition::ALL.into_iter().map(|pos| {
                            let active = app.dynamic_up_panel_pos == pos;
                            let bar_col = if active { t.accent_blue } else { t.text_muted.opacity(0.45) };
                            let body_col = t.bg_card;
                            div()
                                .id(SharedString::from(format!("set-up-pos-{}", pos.short_label())))
                                .p(px(12.0))
                                .rounded(px(14.0))
                                .bg(if active { t.accent_blue_soft } else { t.bg_elevated })
                                .border_1()
                                .border_color(if active { t.accent_blue } else { t.border_subtle })
                                .hover(|s| s.bg(t.bg_card_hover).border_color(t.accent_blue))
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_dynamic_up_panel_pos(pos, cx);
                                }))
                                // Mini layout schematic preview
                                .child(match pos {
                                    UpPanelPosition::Top => div()
                                        .w_full()
                                        .h(px(44.0))
                                        .p(px(5.0))
                                        .rounded(px(9.0))
                                        .bg(t.bg_surface)
                                        .border_1()
                                        .border_color(t.border_subtle)
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .child(div().w_full().h(px(10.0)).rounded(px(4.0)).bg(bar_col))
                                        .child(div().flex_1().w_full().rounded(px(4.0)).bg(body_col))
                                        .into_any_element(),
                                    UpPanelPosition::Left => div()
                                        .w_full()
                                        .h(px(44.0))
                                        .p(px(5.0))
                                        .rounded(px(9.0))
                                        .bg(t.bg_surface)
                                        .border_1()
                                        .border_color(t.border_subtle)
                                        .flex()
                                        .gap(px(4.0))
                                        .child(div().w(px(22.0)).h_full().rounded(px(4.0)).bg(bar_col))
                                        .child(div().flex_1().h_full().rounded(px(4.0)).bg(body_col))
                                        .into_any_element(),
                                    UpPanelPosition::Right => div()
                                        .w_full()
                                        .h(px(44.0))
                                        .p(px(5.0))
                                        .rounded(px(9.0))
                                        .bg(t.bg_surface)
                                        .border_1()
                                        .border_color(t.border_subtle)
                                        .flex()
                                        .gap(px(4.0))
                                        .child(div().flex_1().h_full().rounded(px(4.0)).bg(body_col))
                                        .child(div().w(px(22.0)).h_full().rounded(px(4.0)).bg(bar_col))
                                        .into_any_element(),
                                })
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
                                                .child(pos.label()),
                                        )
                                        .when(active, |d| {
                                            d.child(
                                                div()
                                                    .text_size(px(13.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(t.accent_blue)
                                                    .child("✓"),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(t.text_muted)
                                        .child(pos.desc()),
                                )
                        })),
                ),
        )
        // Dark Mode, Liquid Tint & Telemetry Switches with Folme Spring Physics
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(pref_switch_row(
                    "sw-dark-mode",
                    "☾",
                    "Miuix 黑曜石暗色模式",
                    "关闭后切换为 HyperOS 温润浅灰白主题",
                    app.anims.switch_val("sw-dark-mode", t.is_dark),
                    t,
                    cx.listener(|this, _, _, cx| this.toggle_theme(cx)),
                ))
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(pref_switch_row(
                    "sw-liquid-tint",
                    "✦",
                    "BiliPai 液态主题微染色",
                    "将所选主题主色柔和融入卡片、悬浮面板与高光边框，增强整体沉浸感",
                    app.anims.switch_val("sw-liquid-tint", t.liquid_tint),
                    t,
                    cx.listener(|this, _, _, cx| this.toggle_liquid_tint(cx)),
                ))
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(pref_switch_row(
                    "sw-hud-pill",
                    "◈",
                    "播放器右上角实时遥测 HUD",
                    "以等宽字体显示 D3D11VA 硬解、HDR/DoVi 映射、FPS、吞吐与音频均衡链",
                    app.anims.switch_val("sw-hud-pill", app.show_hud_pill),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.show_hud_pill = !this.show_hud_pill;
                        this.anims.set_switch("sw-hud-pill", this.show_hud_pill);
                        this.save_settings();
                        cx.notify();
                    }),
                )),
        )
}

fn render_danmaku_settings(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    div()
        .max_w(px(860.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(
            div()
                .text_size(px(24.0))
                .font_weight(FontWeight::BOLD)
                .text_color(t.text_primary)
                .child("弹幕引擎与 Pakku 合并"),
        )
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(pref_switch_row(
                    "sw-danmaku-mask",
                    "🛡",
                    "Rust Pakku 重复弹幕智能合并",
                    "自动合并 20 秒内相似刷屏弹幕（例如「加油 ×18」），并分配独立无重叠 60fps 轨道",
                    app.anims
                        .switch_val("sw-danmaku-mask", app.rust_core.enable_danmaku_mask),
                    t,
                    cx.listener(|this, _, _, cx| this.toggle_danmaku_merge(cx)),
                )),
        )
}

fn stat_tile(
    label: &'static str,
    value: String,
    sub: impl Into<SharedString>,
    t: &MiuixTheme,
) -> impl IntoElement {
    div()
        .p(px(14.0))
        .rounded(px(14.0))
        .bg(t.bg_elevated)
        .border_1()
        .border_color(t.border_subtle)
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .text_size(px(11.5))
                .text_color(t.text_secondary)
                .child(label),
        )
        .child(
            div()
                .font_family(t.font_mono)
                .text_size(px(20.0))
                .font_weight(FontWeight::BOLD)
                .text_color(t.text_primary)
                .child(value),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(t.text_muted)
                .child(sub.into()),
        )
}

fn pref_switch_row(
    id: &'static str,
    icon: &'static str,
    title: &'static str,
    subtitle: &'static str,
    progress: f32,
    t: &MiuixTheme,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .py(px(12.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    div()
                        .w(px(32.0))
                        .h(px(32.0))
                        .rounded(px(9.0))
                        .bg(t.bg_elevated)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(14.0))
                        .text_color(t.text_secondary)
                        .child(icon),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.text_primary)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(t.text_muted)
                                .child(subtitle),
                        ),
                ),
        )
        .child(miuix_switch_animated(id, progress, t, on_toggle))
}
