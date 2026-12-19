use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::components::miuix::{miuix_card, miuix_switch_animated};
use crate::state::{InputTarget, PiliApp, Route};
use crate::theme::MiuixTheme;

/// Settings Sub-Page: 播放与画质 (Hardware Decoder, Preferred Quality/Codec, HDR Tone-Mapping, SponsorBlock, Resume).
pub fn render_playback_settings(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let hwdec_modes = [
        ("d3d11va-copy", "D3D11VA Copy（推荐）", "Windows 10/11 稳定高效硬解，防撕裂兼容性最佳"),
        ("d3d12va-copy", "D3D12VA Copy", "DirectX 12 新代硬解路径（需较新显卡驱动）"),
        ("auto-copy", "Auto Copy", "由 libmpv 自动探测最佳可用硬解后端"),
        ("no", "禁用硬解（纯软解）", "使用多核 CPU 解码，排查显卡驱动异常时使用"),
    ];
    let qn_opts: [(u32, &'static str); 5] = [
        (126, "杜比视界"),
        (125, "HDR 真彩"),
        (120, "4K 超清"),
        (116, "1080P 60帧"),
        (80, "1080P 高清"),
    ];
    let codec_opts = ["HEVC", "AV1", "AVC"];
    let tonemap_opts = [
        ("bt.2390", "BT.2390（推荐）"),
        ("hable", "Hable 电影曲线"),
        ("clip", "Clip 原始裁剪"),
    ];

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
                        .child("设置  ›  播放与画质"),
                )
                .child(
                    div()
                        .text_size(px(24.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(t.text_primary)
                        .child("播放、硬解与画质策略"),
                ),
        )
        // Hardware Decoder Selector
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(14.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child("硬件解码模式（实时下发至 libmpv 内核）"),
                )
                .child(
                    div()
                        .w_full()
                        .grid()
                        .grid_cols(2)
                        .gap(px(10.0))
                        .children(hwdec_modes.into_iter().map(|(mode, title, desc)| {
                            let active = app.hwdec_mode == mode;
                            div()
                                .id(SharedString::from(format!("hwdec-{mode}")))
                                .p(px(12.0))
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
                                .hover(|s| s.bg(t.bg_card_hover).border_color(t.accent_blue))
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_hwdec_mode(mode, cx);
                                }))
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
                                                .child(title),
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
                                        .child(desc),
                                )
                        })),
                ),
        )
        // Quality, Codec & HDR Tone-Mapping Preferences
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child("默认清晰度上限偏好"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(8.0))
                                .children(qn_opts.into_iter().map(|(qn, label)| {
                                    let active = app.preferred_qn == qn;
                                    pill_chip(
                                        SharedString::from(format!("pref-qn-{qn}")),
                                        label,
                                        active,
                                        t,
                                        cx.listener(move |this, _, _, cx| {
                                            this.set_preferred_qn(qn, cx);
                                        }),
                                    )
                                })),
                        ),
                )
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child("优先视频编码格式"),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(8.0))
                                .children(codec_opts.into_iter().map(|cdc| {
                                    let active = app.preferred_codec.eq_ignore_ascii_case(cdc);
                                    pill_chip(
                                        SharedString::from(format!("pref-cdc-{cdc}")),
                                        cdc,
                                        active,
                                        t,
                                        cx.listener(move |this, _, _, cx| {
                                            this.set_preferred_codec(cdc, cx);
                                        }),
                                    )
                                })),
                        ),
                )
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child("HDR / 杜比视界 libplacebo 色调映射曲线"),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(8.0))
                                .children(tonemap_opts.into_iter().map(|(curve, label)| {
                                    let active = app.hdr_tonemap == curve;
                                    pill_chip(
                                        SharedString::from(format!("pref-tm-{curve}")),
                                        label,
                                        active,
                                        t,
                                        cx.listener(move |this, _, _, cx| {
                                            this.set_hdr_tonemap(curve, cx);
                                        }),
                                    )
                                })),
                        ),
                ),
        )
        // SponsorBlock & History Auto-Resume switches
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(switch_row(
                    "sw-sponsorblock",
                    "⏭",
                    "BiliSponsorBlock 空降助手（恰饭/片头/片尾标记）",
                    "接入社区空降数据库，在进度条上以彩色分段标出赞助与过场片段",
                    app.anims.switch_val("sw-sponsorblock", app.enable_sponsorblock),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.enable_sponsorblock = !this.enable_sponsorblock;
                        this.anims
                            .set_switch("sw-sponsorblock", this.enable_sponsorblock);
                        this.save_settings();
                        cx.notify();
                    }),
                ))
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(switch_row(
                    "sw-sb-auto",
                    "⚡",
                    "空降助手自动跳过片段",
                    "开启后自动跳过恰饭/推广段落；关闭则改为右下角弹出「点击空降跳过」按钮",
                    app.anims.switch_val("sw-sb-auto", app.sponsorblock_auto_skip),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.sponsorblock_auto_skip = !this.sponsorblock_auto_skip;
                        this.anims
                            .set_switch("sw-sb-auto", this.sponsorblock_auto_skip);
                        this.save_settings();
                        cx.notify();
                    }),
                ))
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(switch_row(
                    "sw-auto-resume",
                    "↺",
                    "观看历史自动断点续播",
                    "从「片库 → 观看历史」打开视频时，自动跳转至上次退出的精确时间点",
                    app.anims.switch_val("sw-auto-resume", app.auto_resume_history),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.auto_resume_history = !this.auto_resume_history;
                        this.anims
                            .set_switch("sw-auto-resume", this.auto_resume_history);
                        this.save_settings();
                        cx.notify();
                    }),
                )),
        )
        // M5-B Windows Native Desktop Integration (Tray, SMTC, Aero Snap)
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .pb(px(4.0))
                        .text_size(px(14.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child("Windows 原生桌面集成"),
                )
                .child(switch_row(
                    "sw-close-tray",
                    "▤",
                    "关闭主窗口时最小化到系统托盘",
                    "隐藏到右下角托盘继续播放「听视频」，右键托盘菜单可恢复或彻底退出",
                    app.anims.switch_val("sw-close-tray", app.close_to_tray),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.close_to_tray = !this.close_to_tray;
                        this.anims.set_switch("sw-close-tray", this.close_to_tray);
                        this.save_settings();
                        cx.notify();
                    }),
                ))
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(switch_row(
                    "sw-smtc",
                    "♪",
                    "WinRT SMTC 系统媒体控制",
                    "同步标题/播放状态至 Windows 媒体浮层并响应键盘播放/暂停/上下首媒体键",
                    app.anims.switch_val("sw-smtc", app.enable_smtc),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.enable_smtc = !this.enable_smtc;
                        this.anims.set_switch("sw-smtc", this.enable_smtc);
                        this.save_settings();
                        cx.notify();
                    }),
                ))
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(switch_row(
                    "sw-aero-snap",
                    "⬚",
                    "无边框窗口 8 向边缘缩放与任务栏安全最大化",
                    "通过 Win32 SetWindowSubclass 注入（重启窗口完全生效）",
                    app.anims.switch_val("sw-aero-snap", app.enable_aero_snap),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.enable_aero_snap = !this.enable_aero_snap;
                        this.anims.set_switch("sw-aero-snap", this.enable_aero_snap);
                        this.save_settings();
                        cx.notify();
                    }),
                )),
        )
        // M5-D Zero-Copy D3D11 GPU HWND + Anime4K GLSL + libass GPU Danmaku
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(14.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child("D3D11 零拷贝 GPU 渲染与 Anime4K 超分（M5-D）"),
                        )
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded(px(7.0))
                                .bg(t.accent_blue_soft)
                                .font_family(t.font_mono)
                                .text_size(px(10.5))
                                .text_color(t.accent_blue)
                                .child(format!(
                                    "已内置 {} 个 GLSL 着色器",
                                    crate::anime4k::count_installed_shaders()
                                )),
                        ),
                )
                .child(switch_row(
                    "sw-gpu-hwnd",
                    "⚡",
                    "启用原生 Win32 子 HWND 零拷贝渲染（vo=gpu / d3d11）",
                    "开启后 4K 画面零拷贝直出并解锁 Anime4K GLSL 实时超分与 GPU libass 弹幕（打开弹窗时自动隐藏表面防遮挡）",
                    app.anims.switch_val("sw-gpu-hwnd", app.enable_gpu_hwnd),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_gpu_hwnd_mode(cx);
                    }),
                ))
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child("Anime4K 实时超分着色器预设"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(8.0))
                                .children(
                                    [
                                        ("off", "关闭超分"),
                                        ("mode_a_fast", "Mode A 快速（S）"),
                                        ("mode_a_hq", "Mode A 均衡（M）"),
                                        ("restore_m", "动画降噪修复（M）"),
                                    ]
                                    .into_iter()
                                    .map(|(preset, label)| {
                                        let active = app.anime4k_preset == preset;
                                        pill_chip(
                                            SharedString::from(format!("a4k-{preset}")),
                                            label,
                                            active,
                                            t,
                                            cx.listener(move |this, _, _, cx| {
                                                this.set_anime4k_preset(preset, cx);
                                            }),
                                        )
                                    }),
                                ),
                        ),
                )
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(switch_row(
                    "sw-gpu-dm",
                    "▤",
                    "GPU 模式下启用 libass 原生弹幕字幕合成",
                    "零撕裂 120fps 将弹幕渲染进 D3D11 视频表面",
                    app.anims.switch_val("sw-gpu-dm", app.enable_gpu_danmaku),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.enable_gpu_danmaku = !this.enable_gpu_danmaku;
                        this.anims
                            .set_switch("sw-gpu-dm", this.enable_gpu_danmaku);
                        this.save_settings();
                        if this.enable_gpu_danmaku {
                            this.sync_gpu_danmaku_ass();
                        }
                        cx.notify();
                    }),
                )),
        )
}

/// Settings Sub-Page: 弹幕与防挡 (Pakku, WebMask, Font, Opacity, Speed, Area, Type Toggles, Block Keywords).
pub fn render_danmaku_settings_full(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let p = &app.danmaku_prefs;
    let focused = app.input_target == InputTarget::BlockKeyword;
    let draft = app.block_keyword_draft.clone();
    let marked = app.block_keyword_marked.clone();
    let has_text = !draft.is_empty() || !marked.is_empty();
    let entity = cx.entity();
    let focus_handle = app.focus_handle.clone();

    let font_opts: [(f32, &'static str); 5] = [
        (0.75, "小 0.75x"),
        (0.9, "偏小 0.9x"),
        (1.0, "标准 1.0x"),
        (1.15, "偏大 1.15x"),
        (1.35, "特大 1.35x"),
    ];
    let op_opts: [(f32, &'static str); 5] = [
        (0.45, "45%"),
        (0.65, "65%"),
        (0.80, "80%"),
        (0.95, "95%"),
        (1.0, "100%"),
    ];
    let speed_opts: [(f32, &'static str); 4] = [
        (0.75, "柔和 0.75x"),
        (1.0, "标准 1.0x"),
        (1.25, "敏捷 1.25x"),
        (1.5, "极速 1.5x"),
    ];
    let area_opts: [(f32, &'static str); 4] = [
        (0.25, "1/4 屏"),
        (0.50, "半屏"),
        (0.75, "3/4 屏"),
        (1.0, "全屏"),
    ];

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
                        .child("设置  ›  弹幕与防挡"),
                )
                .child(
                    div()
                        .text_size(px(24.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(t.text_primary)
                        .child("弹幕引擎、WebMask 人像防挡与屏蔽词"),
                ),
        )
        // Core switches: Pakku + WebMask
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(switch_row(
                    "sw-danmaku-mask",
                    "🛡",
                    "Rust Pakku 重复弹幕智能合并",
                    "自动合并 20 秒内相似刷屏弹幕（例如「加油 ×18」），并锁定无重叠 60fps 轨道",
                    app.anims
                        .switch_val("sw-danmaku-mask", app.rust_core.enable_danmaku_mask),
                    t,
                    cx.listener(|this, _, _, cx| this.toggle_danmaku_merge(cx)),
                ))
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(switch_row(
                    "sw-webmask",
                    "🧑",
                    "Rust WebMask 人物轮廓智能防挡",
                    "由 pili_core::danmaku_mask 解析 B 站蒙版帧，弹幕经过人像主体区域时自动柔和淡化",
                    app.anims.switch_val("sw-webmask", app.enable_webmask),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.enable_webmask = !this.enable_webmask;
                        this.anims.set_switch("sw-webmask", this.enable_webmask);
                        this.save_settings();
                        cx.notify();
                    }),
                )),
        )
        // Visual parameters: Font, Opacity, Speed, Area
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(7.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child("弹幕字号缩放"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(8.0))
                                .children(font_opts.into_iter().map(|(val, label)| {
                                    pill_chip(
                                        SharedString::from(format!("dm-font-{label}")),
                                        label,
                                        (p.font_scale - val).abs() < 0.05,
                                        t,
                                        cx.listener(move |this, _, _, cx| {
                                            this.danmaku_prefs.font_scale = val;
                                            this.reschedule_danmaku_now(cx);
                                        }),
                                    )
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(7.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child("弹幕不透明度"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(8.0))
                                .children(op_opts.into_iter().map(|(val, label)| {
                                    pill_chip(
                                        SharedString::from(format!("dm-op-{label}")),
                                        label,
                                        (p.opacity - val).abs() < 0.05,
                                        t,
                                        cx.listener(move |this, _, _, cx| {
                                            this.danmaku_prefs.opacity = val;
                                            this.save_settings();
                                            cx.notify();
                                        }),
                                    )
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(7.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child("弹幕滚动速度"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(8.0))
                                .children(speed_opts.into_iter().map(|(val, label)| {
                                    pill_chip(
                                        SharedString::from(format!("dm-spd-{label}")),
                                        label,
                                        (p.speed - val).abs() < 0.05,
                                        t,
                                        cx.listener(move |this, _, _, cx| {
                                            this.danmaku_prefs.speed = val;
                                            this.reschedule_danmaku_now(cx);
                                        }),
                                    )
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(7.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child("弹幕显示区域（轨道覆盖高度）"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(8.0))
                                .children(area_opts.into_iter().map(|(val, label)| {
                                    pill_chip(
                                        SharedString::from(format!("dm-area-{label}")),
                                        label,
                                        (p.area - val).abs() < 0.12,
                                        t,
                                        cx.listener(move |this, _, _, cx| {
                                            this.danmaku_prefs.area = val;
                                            this.reschedule_danmaku_now(cx);
                                        }),
                                    )
                                })),
                        ),
                ),
        )
        // Type switches (Scroll / Top / Bottom / Color)
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(switch_row(
                    "sw-dm-scroll",
                    "→",
                    "显示滚动弹幕",
                    "关闭后隐藏常规从右向左滚动的弹幕",
                    app.anims.switch_val("sw-dm-scroll", p.show_scroll),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.danmaku_prefs.show_scroll = !this.danmaku_prefs.show_scroll;
                        this.anims
                            .set_switch("sw-dm-scroll", this.danmaku_prefs.show_scroll);
                        this.reschedule_danmaku_now(cx);
                    }),
                ))
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(switch_row(
                    "sw-dm-top",
                    "⊤",
                    "显示顶部固定弹幕",
                    "显示画面上方居中停留的弹幕",
                    app.anims.switch_val("sw-dm-top", p.show_top),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.danmaku_prefs.show_top = !this.danmaku_prefs.show_top;
                        this.anims
                            .set_switch("sw-dm-top", this.danmaku_prefs.show_top);
                        this.reschedule_danmaku_now(cx);
                    }),
                ))
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(switch_row(
                    "sw-dm-bottom",
                    "⊥",
                    "显示底部固定弹幕",
                    "关闭可彻底避免底部弹幕遮挡双语字幕",
                    app.anims.switch_val("sw-dm-bottom", p.show_bottom),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.danmaku_prefs.show_bottom = !this.danmaku_prefs.show_bottom;
                        this.anims
                            .set_switch("sw-dm-bottom", this.danmaku_prefs.show_bottom);
                        this.reschedule_danmaku_now(cx);
                    }),
                ))
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .child(switch_row(
                    "sw-dm-color",
                    "🎨",
                    "允许彩色弹幕",
                    "关闭后所有弹幕强制转为纯净白色，视觉更清爽",
                    app.anims.switch_val("sw-dm-color", p.show_color),
                    t,
                    cx.listener(|this, _, _, cx| {
                        this.danmaku_prefs.show_color = !this.danmaku_prefs.show_color;
                        this.anims
                            .set_switch("sw-dm-color", this.danmaku_prefs.show_color);
                        this.reschedule_danmaku_now(cx);
                    }),
                )),
        )
        // Keyword blocklist
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child("弹幕关键词屏蔽"),
                )
                .child(
                    div()
                        .id("dm-kw-box")
                        .relative()
                        .h(px(38.0))
                        .px(px(12.0))
                        .rounded(px(12.0))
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
                            this.input_target = InputTarget::BlockKeyword;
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
                        .child(if has_text {
                            div()
                                .flex()
                                .items_center()
                                .text_size(px(12.5))
                                .text_color(t.text_primary)
                                .child(draft)
                                .when(!marked.is_empty(), |m| {
                                    m.child(div().text_color(t.accent_cyan).child(marked))
                                })
                                .into_any_element()
                        } else {
                            div()
                                .text_size(px(12.5))
                                .text_color(t.text_muted)
                                .child("输入要屏蔽的弹幕关键词，按 Enter 添加...")
                                .into_any_element()
                        })
                        .child(
                            div()
                                .id("dm-kw-add")
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded(px(8.0))
                                .bg(t.accent_blue)
                                .text_size(px(11.5))
                                .text_color(rgb(0xFFFFFF))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.add_danmaku_block_keyword(cx);
                                }))
                                .child("+ 添加"),
                        ),
                )
                .when(!p.block_keywords.is_empty(), |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.0))
                            .children(p.block_keywords.iter().enumerate().map(|(i, kw)| {
                                div()
                                    .id(SharedString::from(format!("dm-kw-pill-{i}")))
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(10.0))
                                    .bg(t.bg_elevated)
                                    .border_1()
                                    .border_color(t.border_subtle)
                                    .hover(|s| s.border_color(t.accent_pink))
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .text_size(px(12.0))
                                    .text_color(t.text_primary)
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.remove_danmaku_block_keyword(i, cx);
                                    }))
                                    .child(kw.clone())
                                    .child(div().text_color(t.accent_pink).child("×"))
                            })),
                    )
                }),
        )
        // M5-C Content Filter Logs Card
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child(format!("内容过滤与命中日志（{} 条）", app.filter_logs.len())),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .id("btn-add-video-tag")
                                        .h(px(26.0))
                                        .px(px(10.0))
                                        .rounded(px(8.0))
                                        .bg(t.nav_active_bg)
                                        .hover(|s| s.opacity(0.85))
                                        .flex()
                                        .items_center()
                                        .text_size(px(11.0))
                                        .text_color(t.nav_active_fg)
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let kw = format!(
                                                "{}{}",
                                                this.block_keyword_draft,
                                                this.block_keyword_marked
                                            );
                                            if !kw.trim().is_empty() {
                                                this.add_blocked_tag(kw, cx);
                                                this.block_keyword_draft.clear();
                                                this.block_keyword_marked.clear();
                                            } else {
                                                this.show_toast("请先在上方输入框填写要屏蔽的标题词/标签", cx);
                                            }
                                        }))
                                        .child("+ 设为视频屏蔽词"),
                                )
                                .when(!app.filter_logs.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .id("btn-clear-filter-logs")
                                            .text_size(px(11.5))
                                            .text_color(t.accent_pink)
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.clear_filter_logs(cx);
                                            }))
                                            .child("清空日志"),
                                    )
                                }),
                        ),
                )
                .when(!app.blocked_tags.is_empty(), |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.0))
                            .children(app.blocked_tags.iter().enumerate().map(|(i, tag)| {
                                div()
                                    .id(SharedString::from(format!("vtag-pill-{i}")))
                                    .px(px(9.0))
                                    .py(px(3.0))
                                    .rounded(px(9.0))
                                    .bg(t.accent_pink.opacity(0.14))
                                    .border_1()
                                    .border_color(t.accent_pink.opacity(0.4))
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .text_size(px(11.5))
                                    .text_color(t.text_primary)
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.remove_blocked_tag(i, cx);
                                    }))
                                    .child(format!("#{tag}"))
                                    .child(div().text_color(t.accent_pink).child("×"))
                            })),
                    )
                })
                .when(app.filter_logs.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.text_muted)
                            .child("暂无屏蔽命中记录。在卡片右键屏蔽 UP 主或添加屏蔽关键词后将自动记录。"),
                    )
                })
                .children(app.filter_logs.iter().take(12).map(|log| {
                    div()
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(9.0))
                        .bg(t.bg_elevated)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .text_size(px(11.5))
                        .child(
                            div()
                                .text_color(t.text_primary)
                                .child(format!("[{}] {}", log.kind, log.target)),
                        )
                        .child(
                            div()
                                .font_family(t.font_mono)
                                .text_color(t.text_muted)
                                .child(log.reason.clone()),
                        )
                })),
        )
}

/// Settings Sub-Page: 缓存与导出
pub fn render_cache_settings(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let total_mp4_mb: f64 = app.local_exports.iter().map(|f| f.size_mb).sum();
    let dir_str = app.download_dir.display().to_string();
    let dir_open = app.download_dir.clone();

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
                        .child("设置  ›  缓存与导出"),
                )
                .child(
                    div()
                        .text_size(px(24.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(t.text_primary)
                        .child("缓存管理与无损 MP4 导出目录"),
                ),
        )
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .w_full()
                        .grid()
                        .grid_cols(3)
                        .gap(px(12.0))
                        .child(mini_stat(
                            "内存封面与头像缓存",
                            format!("{} 张", app.cover_cache.len()),
                            "LRU 上限 200 张 · 退出自动释放",
                            t,
                        ))
                        .child(mini_stat(
                            "进度条雪碧图缓存",
                            format!("{} 组", app.videoshot_sprites.len()),
                            "用于播放器悬停零延迟预览",
                            t,
                        ))
                        .child(mini_stat(
                            "本地已导出无损 MP4",
                            format!("{} 个 · {:.1} MB", app.local_exports.len(), total_mp4_mb),
                            "纯 Rust 零重编码封装",
                            t,
                        )),
                )
                .child(
                    div()
                        .p(px(12.0))
                        .rounded(px(12.0))
                        .bg(t.bg_elevated)
                        .border_1()
                        .border_color(t.border_subtle)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(t.text_primary)
                                        .child("默认 MP4 导出目录"),
                                )
                                .child(
                                    div()
                                        .font_family(t.font_mono)
                                        .text_size(px(11.5))
                                        .text_color(t.text_muted)
                                        .child(dir_str),
                                ),
                        )
                        .child(
                            div()
                                .id("btn-open-dl-dir")
                                .h(px(34.0))
                                .px(px(14.0))
                                .rounded(px(10.0))
                                .bg(t.accent_blue)
                                .flex()
                                .items_center()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(0xFFFFFF))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let _ = std::fs::create_dir_all(&dir_open);
                                    let _ = std::process::Command::new("explorer")
                                        .arg(&dir_open)
                                        .spawn();
                                    this.show_toast("已在资源管理器中打开导出目录", cx);
                                }))
                                .child("📂 打开文件夹"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .id("btn-clear-cache")
                                .h(px(36.0))
                                .px(px(16.0))
                                .rounded(px(11.0))
                                .bg(t.accent_pink.opacity(0.2))
                                .border_1()
                                .border_color(t.accent_pink)
                                .hover(|s| s.bg(t.accent_pink).text_color(rgb(0xFFFFFF)))
                                .flex()
                                .items_center()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.accent_pink)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.clear_image_and_temp_cache(cx);
                                }))
                                .child("🧹 一键清理图片与临时分片缓存"),
                        )
                        .child(
                            div()
                                .id("btn-goto-dl-center")
                                .h(px(36.0))
                                .px(px(16.0))
                                .rounded(px(11.0))
                                .bg(t.bg_elevated)
                                .border_1()
                                .border_color(t.border_subtle)
                                .hover(|s| s.bg(t.bg_card_hover))
                                .flex()
                                .items_center()
                                .text_size(px(12.5))
                                .text_color(t.text_primary)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.navigate(Route::Download, cx);
                                }))
                                .child("查看下载与导出中心 →"),
                        ),
                ),
        )
        // M5-B Portable Storage Status + M5-C Local ZIP & WebDAV Backup
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(14.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child("配置备份（ZIP / WebDAV）与便携存储"),
                        )
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded(px(7.0))
                                .bg(t.accent_blue_soft)
                                .font_family(t.font_mono)
                                .text_size(px(10.5))
                                .text_color(t.accent_blue)
                                .child(if crate::theme::is_portable_mode() {
                                    "便携模式 (exe/data)"
                                } else {
                                    "标准模式 (%LOCALAPPDATA%)"
                                }),
                        ),
                )
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_size(px(11.0))
                        .text_color(t.text_muted)
                        .child(format!(
                            "当前配置目录：{}",
                            crate::theme::storage_dir().display()
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .id("btn-zip-export")
                                .h(px(34.0))
                                .px(px(14.0))
                                .rounded(px(10.0))
                                .bg(t.accent_blue)
                                .flex()
                                .items_center()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xFFFFFF))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.export_local_zip_backup(cx);
                                }))
                                .child("导出 ZIP 备份"),
                        )
                        .child(
                            div()
                                .id("btn-zip-import")
                                .h(px(34.0))
                                .px(px(14.0))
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
                                    this.import_local_zip_backup(cx);
                                }))
                                .child("从 ZIP 恢复"),
                        )
                        .child(
                            div()
                                .id("btn-webdav-up")
                                .h(px(34.0))
                                .px(px(14.0))
                                .rounded(px(10.0))
                                .bg(t.bg_elevated)
                                .border_1()
                                .border_color(t.border_subtle)
                                .hover(|s| s.bg(t.bg_card_hover))
                                .flex()
                                .items_center()
                                .text_size(px(12.0))
                                .text_color(t.text_secondary)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.run_webdav_upload(cx);
                                }))
                                .child("☁ 上传 WebDAV"),
                        )
                        .child(
                            div()
                                .id("btn-webdav-dl")
                                .h(px(34.0))
                                .px(px(14.0))
                                .rounded(px(10.0))
                                .bg(t.bg_elevated)
                                .border_1()
                                .border_color(t.border_subtle)
                                .hover(|s| s.bg(t.bg_card_hover))
                                .flex()
                                .items_center()
                                .text_size(px(12.0))
                                .text_color(t.text_secondary)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.run_webdav_download(cx);
                                }))
                                .child("☁ 拉取 WebDAV"),
                        ),
                ),
        )
}

/// Settings Sub-Page: 关于 + Full Shortcut Cheat-Sheet + GitHub Release Checker
pub fn render_about_settings(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let shortcuts: [(&'static str, &'static str); 12] = [
        ("Ctrl + K", "全局命令面板：搜索全站视频或粘贴 BV 号极速空降"),
        ("Space", "播放 / 暂停（剧场、听视频 & 直播间）"),
        ("← / →", "快退 / 快进 5 秒"),
        ("Shift + ← / →", "快退 / 快进 10 秒"),
        ("0 ~ 9", "按 0% ~ 90% 百分比精确跳转进度"),
        ("长按 →", "临时开启 2.5x 倍速快进，松手瞬间恢复原倍速"),
        ("↑ / ↓ / 滚轮", "精细调节音量增益（0% ~ 400% + alimiter 防削波）"),
        ("M", "静音 / 取消静音"),
        ("D", "一键开关屏幕弹幕"),
        ("W", "切换宽屏剧场模式 / 右侧检查器"),
        ("F / Enter / 双击", "切换真正的视频全屏模式（自动隐藏标题栏、侧栏与检查器）"),
        ("Alt + P / [ / ]", "切换置顶迷你画中画 · 上一集 / 下一集"),
    ];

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
                        .child("设置  ›  关于 BiliPaw"),
                )
                .child(
                    div()
                        .text_size(px(24.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(t.text_primary)
                        .child("BiliPaw · 纯正 Miuix 旗舰版"),
                ),
        )
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(t.text_primary)
                                .child("纯 Rust + GPUI 原生 Windows 哔哩哔哩桌面客户端"),
                        )
                        .child(
                            div()
                                .font_family(t.font_mono)
                                .text_size(px(11.5))
                                .text_color(t.text_secondary)
                                .child("HyperOS Miuix & BiliPai 设计语言 · libmpv + libplacebo HDR/DoVi · pili_core 加速套件"),
                        )
                        .when_some(app.latest_version_msg.clone(), |d, msg| {
                            d.child(
                                div()
                                    .font_family(t.font_mono)
                                    .text_size(px(11.5))
                                    .text_color(t.accent_cyan)
                                    .child(msg),
                            )
                        }),
                )
                .child(
                    div()
                        .id("btn-check-update")
                        .h(px(36.0))
                        .px(px(15.0))
                        .rounded(px(11.0))
                        .bg(t.accent_blue)
                        .hover(|s| s.opacity(0.9))
                        .flex()
                        .items_center()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xFFFFFF))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.check_latest_version(cx);
                        }))
                        .child(if app.checking_version {
                            "↻ 检查中..."
                        } else {
                            "☁ 检查 GitHub 更新"
                        }),
                ),
        )
        .child(
            miuix_card(t)
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(14.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child("键盘快捷键速查表"),
                )
                .child(
                    div()
                        .w_full()
                        .grid()
                        .grid_cols(2)
                        .gap(px(8.0))
                        .children(shortcuts.into_iter().map(|(k, desc)| {
                            div()
                                .p(px(10.0))
                                .rounded(px(11.0))
                                .bg(t.bg_elevated)
                                .border_1()
                                .border_color(t.border_subtle)
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .px(px(7.0))
                                        .py(px(3.0))
                                        .rounded(px(6.0))
                                        .bg(t.accent_blue_soft)
                                        .font_family(t.font_mono)
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(t.accent_blue)
                                        .child(k),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .text_size(px(11.5))
                                        .text_color(t.text_secondary)
                                        .child(desc),
                                )
                        })),
                ),
        )
}

fn pill_chip(
    id: SharedString,
    label: &'static str,
    active: bool,
    t: &MiuixTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(32.0))
        .px(px(13.0))
        .rounded(px(11.0))
        .bg(if active { t.accent_blue } else { t.bg_elevated })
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
                s.bg(t.bg_card_hover).border_color(t.accent_blue)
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
            t.text_primary
        })
        .cursor_pointer()
        .on_click(on_click)
        .child(label)
}

fn mini_stat(
    label: &'static str,
    value: String,
    sub: &'static str,
    t: &MiuixTheme,
) -> impl IntoElement {
    div()
        .p(px(13.0))
        .rounded(px(13.0))
        .bg(t.bg_elevated)
        .border_1()
        .border_color(t.border_subtle)
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(div().text_size(px(11.5)).text_color(t.text_secondary).child(label))
        .child(
            div()
                .font_family(t.font_mono)
                .text_size(px(16.0))
                .font_weight(FontWeight::BOLD)
                .text_color(t.text_primary)
                .child(value),
        )
        .child(div().text_size(px(10.5)).text_color(t.text_muted).child(sub))
}

fn switch_row(
    id: &'static str,
    icon: &'static str,
    title: &'static str,
    subtitle: &'static str,
    progress: f32,
    t: &MiuixTheme,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .py(px(11.0))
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
