#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod anim;
mod anime4k;
mod backup;
mod components;
mod covers;
mod danmaku;
mod pages;
mod state;
mod theme;
mod win_native;

use gpui::prelude::FluentBuilder;
use gpui::*;
use pili_mpv::AudioNormMode;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::components::login_modal::render_login_modal;
use crate::components::nav_rail::render_nav_rail;
use crate::components::overlays::{
    render_bangumi_modal, render_context_menu, render_lightbox, render_ocr_modal,
};
use crate::components::titlebar::render_titlebar;
use crate::components::top_bar::render_content_top_bar;
use crate::pages::download::render_download_page;
use crate::pages::dynamic::render_dynamic_page;
use crate::pages::home::render_home_page;
use crate::pages::library::render_library_page;
use crate::pages::listen::render_listen_page;
use crate::pages::live::render_live_page;
use crate::pages::messages::render_messages_page;
use crate::pages::player::render_player_page;
use crate::pages::settings::render_settings_page;
use crate::pages::space::render_up_space_page;
use crate::state::{InputTarget, PiliApp, Route, SettingsCategory};
use crate::theme::NavLayout;

actions!(
    pili_app,
    [
        ToggleCommandPalette,
        CloseOverlay,
        TogglePlayPause,
        ToggleFullscreen
    ]
);

impl Render for PiliApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Release replaced GPU frames & evicted covers so VRAM stays flat during long sessions
        for old in self.pending_drop_frames.drain(..) {
            let _ = window.drop_image(old);
        }
        let t = &self.theme;

        div()
            .relative()
            .size_full()
            .bg(if t.use_ambient_backdrop {
                linear_gradient(
                    130.0,
                    linear_color_stop(t.ambient_left, 0.0),
                    linear_color_stop(t.ambient_right, 1.0),
                )
            } else {
                t.bg_canvas.into()
            })
            .font_family(t.font_sans)
            .text_color(t.text_primary)
            .flex()
            .flex_col()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                this.handle_key_down(ev, window, cx);
            }))
            .on_key_up(cx.listener(|this, ev: &KeyUpEvent, _, cx| {
                this.handle_key_up(ev, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleCommandPalette, window, cx| {
                if this.show_command_palette {
                    this.show_command_palette = false;
                    this.input_target = InputTarget::None;
                    this.search_marked_text.clear();
                    cx.notify();
                } else {
                    this.open_command_palette(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &CloseOverlay, window, cx| {
                if this.show_command_palette
                    || this.show_audio_popover
                    || this.show_quality_menu
                    || this.show_login_modal
                    || this.context_menu.is_some()
                    || this.lightbox_url.is_some()
                    || this.ocr_result_text.is_some()
                    || this.active_bangumi_modal.is_some()
                    || this.input_target != InputTarget::None
                {
                    this.show_command_palette = false;
                    this.input_target = InputTarget::None;
                    this.search_marked_text.clear();
                    this.danmaku_marked_text.clear();
                    this.comment_marked_text.clear();
                    this.settings_search_marked.clear();
                    this.up_space_marked.clear();
                    this.block_keyword_marked.clear();
                    this.note_marked_text.clear();
                    this.show_audio_popover = false;
                    this.show_quality_menu = false;
                    this.context_menu = None;
                    this.lightbox_url = None;
                    this.ocr_result_text = None;
                    this.active_bangumi_modal = None;
                    this.close_login_modal(cx);
                } else if this.video_fullscreen {
                    this.exit_video_fullscreen(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &TogglePlayPause, _, cx| {
                if !this.is_text_input_active()
                    && !this.show_login_modal
                    && (this.route == Route::Player
                        || this.route == Route::Listen
                        || (this.route == Route::Live && this.active_live.is_some()))
                {
                    this.toggle_play_pause(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleFullscreen, window, cx| {
                this.toggle_video_fullscreen(window, cx);
            }))
            // 1. Frameless 38px Miuix Top Titlebar (auto-hidden in Video Fullscreen & Mini-Player!)
            .when(
                !((self.route == Route::Player && (self.mini_player_mode || self.video_fullscreen))
                    || (self.route == Route::Live && self.active_live.is_some() && self.video_fullscreen)),
                |d| d.child(render_titlebar(self, cx)),
            )
            // 2. Main Body: Adaptive Left / Right / Bottom Nav + Content Top Bar + Route Page
            .child({
                let is_immersive = (self.route == Route::Player
                    && (self.mini_player_mode || self.video_fullscreen))
                    || (self.route == Route::Live
                        && self.active_live.is_some()
                        && self.video_fullscreen);
                let show_top_bar = !is_immersive
                    && !matches!(self.route, Route::Player | Route::Settings | Route::UpSpace);
                let p = self.anims.page_enter.value.clamp(0.0, 1.0);
                let slide_y = if is_immersive {
                    0.0
                } else {
                    ((1.0 - p) * 12.0).max(0.0)
                };
                let content_col = div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .when(show_top_bar, |d| d.child(render_content_top_bar(self, cx)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .overflow_hidden()
                            .flex()
                            .pt(px(slide_y))
                            .opacity(if is_immersive { 1.0 } else { 0.40 + p * 0.60 })
                            .child(match self.route {
                                Route::Dynamic => {
                                    render_dynamic_page(self, window, cx).into_any_element()
                                }
                                Route::Library => {
                                    render_library_page(self, window, cx).into_any_element()
                                }
                                Route::Listen => {
                                    render_listen_page(self, cx).into_any_element()
                                }
                                Route::Messages => {
                                    render_messages_page(self, cx).into_any_element()
                                }
                                Route::UpSpace => {
                                    render_up_space_page(self, window, cx).into_any_element()
                                }
                                Route::Player => render_player_page(self, cx).into_any_element(),
                                Route::Live => render_live_page(self, cx).into_any_element(),
                                Route::Download => {
                                    render_download_page(self, cx).into_any_element()
                                }
                                Route::Settings => {
                                    render_settings_page(self, cx).into_any_element()
                                }
                                _ => render_home_page(self, window, cx).into_any_element(),
                            }),
                    );

                match self.nav_layout {
                    NavLayout::Bottom => div()
                        .flex_1()
                        .w_full()
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .child(content_col)
                        .when(!is_immersive, |d| d.child(render_nav_rail(self, cx)))
                        .into_any_element(),
                    NavLayout::Right => div()
                        .flex_1()
                        .w_full()
                        .overflow_hidden()
                        .flex()
                        .child(content_col)
                        .when(!is_immersive, |d| d.child(render_nav_rail(self, cx)))
                        .into_any_element(),
                    NavLayout::Left => div()
                        .flex_1()
                        .w_full()
                        .overflow_hidden()
                        .flex()
                        .when(!is_immersive, |d| d.child(render_nav_rail(self, cx)))
                        .child(content_col)
                        .into_any_element(),
                }
            })
            // 3. Hermes-inspired Ctrl+K Live Search & BV Jump Command Palette
            .when(self.show_command_palette, |d| {
                d.child(render_command_palette(self, cx))
            })
            // 4. Bilibili Web QR Login & Account Modal
            .when(self.show_login_modal, |d| {
                d.child(render_login_modal(self, cx))
            })
            // 5. Bangumi / PGC Direct Detail & Episode Picker Modal
            .when(self.active_bangumi_modal.is_some(), |d| {
                d.child(render_bangumi_modal(self, cx))
            })
            // 6. Floating Right-Click Context Menu for Video Cards
            .when_some(self.context_menu.clone(), |d, menu| {
                d.child(render_context_menu(self, &menu, window, cx))
            })
            // 7. Full-Screen Image Lightbox (Comment Pictures & Dynamic Draw Images)
            .when_some(self.lightbox_url.clone(), |d, url| {
                d.child(render_lightbox(self, &url, cx))
            })
            // 8. M5-D WinRT OCR Recognized Text Modal
            .when_some(self.ocr_result_text.clone(), |d, txt| {
                d.child(render_ocr_modal(self, &txt, cx))
            })
            // 5. Floating Miuix Toast Pill with Folme Spring Slide
            .when_some(self.toast_msg.clone(), |d, msg| {
                let tp = self.anims.toast_slide.value.clamp(0.0, 1.15);
                let bottom_px = 10.0 + tp * 18.0;
                d.child(
                    div()
                        .absolute()
                        .bottom(px(bottom_px))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .opacity(tp.clamp(0.0, 1.0))
                        .child(
                            div()
                                .px(px(16.0))
                                .py(px(9.0))
                                .rounded(px(14.0))
                                .bg(rgb(0x242424))
                                .border_1()
                                .border_color(rgb(0x393939))
                                .shadow_lg()
                                .text_size(px(12.5))
                                .text_color(rgb(0xF2F2F2))
                                .child(msg),
                        ),
                )
            })
    }
}

fn render_command_palette(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let entity = cx.entity();
    let focus_handle = app.focus_handle.clone();
    let query = app.search_query.clone();
    let marked = app.search_marked_text.clone();
    let has_text = !query.is_empty() || !marked.is_empty();
    let detected_bvid = pili_bili::extract_bvid(&query);

    let items: [(&'static str, &'static str, &'static str); 6] = [
        ("🔑", "哔哩哔哩扫码登录 / 账号管理（解锁 4K 与个性推荐）", "Account"),
        ("▶", "打开本地视频文件（实测 libmpv 硬解 + 音量均衡）", "Local"),
        ("♫", "切换音频均衡：动态响度增强（推荐）", "dynaudnorm+"),
        ("♫", "切换音频均衡：预设 loudnorm（EBU R128 2-Pass）", "loudnorm"),
        ("⚡", "触发 Rust 多 CDN 并发节点测速优选", "pili_core"),
        ("◐", "切换 Miuix 深色 / 浅色外观主题", "Theme"),
    ];

    let mp = app.anims.palette_modal.value.clamp(0.0, 1.08);
    let top_pad = 82.0 - (mp - 1.0) * 18.0 + (1.0 - mp.min(1.0)) * 18.0;

    div()
        .id("cmd-palette-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x0000007C))
        .opacity(mp.clamp(0.0, 1.0))
        .flex()
        .items_start()
        .justify_center()
        .pt(px(top_pad.max(60.0)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.show_command_palette = false;
                this.search_marked_text.clear();
                cx.notify();
            }),
        )
        .child(
            div()
                .w(px(580.0))
                .p(px(16.0))
                .rounded(px(22.0))
                .bg(t.bg_surface)
                .border_1()
                .border_color(t.border_glass)
                .shadow_2xl()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                // Native IME + WM_CHAR interactive search input bar
                .child(
                    div()
                        .relative()
                        .h(px(44.0))
                        .px(px(12.0))
                        .rounded(px(14.0))
                        .bg(t.bg_card)
                        .border_1()
                        .border_color(t.accent_blue)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        // Invisible zero-overhead IME anchor bound to this input box's exact bounds
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .child(canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, cx| {
                                        window.handle_input(
                                            &focus_handle,
                                            ElementInputHandler::new(bounds, entity.clone()),
                                            cx,
                                        );
                                    },
                                )),
                        )
                        .child(
                            div()
                                .flex_1()
                                .overflow_hidden()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .text_color(t.accent_blue)
                                        .child("🔍"),
                                )
                                .child(if has_text {
                                    div()
                                        .flex()
                                        .items_center()
                                        .text_size(px(13.5))
                                        .text_color(t.text_primary)
                                        .child(query.clone())
                                        .when(!marked.is_empty(), |d| {
                                            d.child(
                                                div()
                                                    .text_color(t.accent_cyan)
                                                    .border_b_1()
                                                    .border_color(t.accent_cyan)
                                                    .child(marked.clone()),
                                            )
                                        })
                                        .child(
                                            div()
                                                .w(px(2.0))
                                                .h(px(16.0))
                                                .ml(px(2.0))
                                                .bg(t.accent_cyan),
                                        )
                                        .into_any_element()
                                } else {
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(t.text_muted)
                                        .child("输入关键词搜索 B 站，或 Ctrl+V 粘贴 BV 号 / 视频链接...")
                                        .into_any_element()
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .when(has_text, |d| {
                                    d.child(
                                        div()
                                            .id("cmd-clear-query")
                                            .w(px(24.0))
                                            .h(px(24.0))
                                            .rounded(px(7.0))
                                            .hover(|s| s.bg(t.bg_elevated))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(13.0))
                                            .text_color(t.text_muted)
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.search_query.clear();
                                                this.search_marked_text.clear();
                                                cx.notify();
                                            }))
                                            .child("×"),
                                    )
                                })
                                .child(
                                    div()
                                        .id("cmd-submit-search")
                                        .h(px(30.0))
                                        .px(px(12.0))
                                        .rounded(px(9.0))
                                        .bg(t.accent_blue)
                                        .hover(|s| s.bg(rgb(0x3B8BFF)))
                                        .flex()
                                        .items_center()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(0xFFFFFF))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let q = format!(
                                                "{}{}",
                                                this.search_query, this.search_marked_text
                                            );
                                            if !q.trim().is_empty() {
                                                this.submit_search(q, cx);
                                            }
                                        }))
                                        .child(if detected_bvid.is_some() {
                                            "空降播放 ↵"
                                        } else {
                                            "搜索 ↵"
                                        }),
                                ),
                        ),
                )
                // Contextual search/BV action banner when user has typed text
                .when(has_text, |d| {
                    let action_text = match &detected_bvid {
                        Some(bv) => format!("🚀 直接空降播放 B 站视频：{bv}"),
                        None => format!("🔎 在 B 站全站搜索「{query}{marked}」"),
                    };
                    d.child(
                        div()
                            .id("cmd-live-action")
                            .h(px(40.0))
                            .px(px(12.0))
                            .rounded(px(12.0))
                            .bg(t.accent_blue_soft)
                            .border_1()
                            .border_color(t.accent_blue)
                            .flex()
                            .items_center()
                            .justify_between()
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                let q = format!(
                                    "{}{}",
                                    this.search_query, this.search_marked_text
                                );
                                this.submit_search(q, cx);
                            }))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(action_text),
                            )
                            .child(
                                div()
                                    .font_family(t.font_mono)
                                    .text_size(px(10.5))
                                    .text_color(t.accent_cyan)
                                    .child("ENTER"),
                            ),
                    )
                })
                // Quick command actions
                .children(items.into_iter().enumerate().map(|(idx, (icon, label, tag))| {
                    div()
                        .id(SharedString::from(format!("cmd-item-{idx}")))
                        .h(px(38.0))
                        .px(px(12.0))
                        .rounded(px(12.0))
                        .hover(|s| s.bg(t.bg_card_hover))
                        .flex()
                        .items_center()
                        .justify_between()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.show_command_palette = false;
                            match idx {
                                0 => this.open_login_modal(cx),
                                1 => this.open_local_file_dialog(cx),
                                2 => this.set_audio_norm(AudioNormMode::DynaudnormBoost, cx),
                                3 => this.set_audio_norm(AudioNormMode::Loudnorm, cx),
                                4 => {
                                    this.settings_cat = SettingsCategory::RustCore;
                                    this.navigate(Route::Settings, cx);
                                    this.run_cdn_probe(cx);
                                }
                                _ => this.toggle_theme(cx),
                            }
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(div().text_size(px(14.0)).text_color(t.accent_blue).child(icon))
                                .child(div().text_size(px(12.5)).text_color(t.text_primary).child(label)),
                        )
                        .child(
                            div()
                                .px(px(7.0))
                                .py(px(2.0))
                                .rounded(px(6.0))
                                .bg(t.bg_elevated)
                                .font_family(t.font_mono)
                                .text_size(px(10.5))
                                .text_color(t.text_muted)
                                .child(tag),
                        )
                })),
        )
}

fn main() {
    Application::new().run(|cx: &mut App| {
        cx.bind_keys([
            KeyBinding::new("ctrl-k", ToggleCommandPalette, None),
            KeyBinding::new("escape", CloseOverlay, None),
            KeyBinding::new("space", TogglePlayPause, None),
            KeyBinding::new("f11", ToggleFullscreen, None),
        ]);

        let bounds = Bounds::centered(None, size(px(1380.0), px(840.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("BiliPaw — Rust + GPUI (Miuix)".into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            window_min_size: Some(size(px(1020.0), px(640.0))),
            ..Default::default()
        };

        cx.open_window(options, |window, cx| {
            let saved = crate::theme::PersistedSettings::load();
            if let Ok(wh) = HasWindowHandle::window_handle(window) {
                if let RawWindowHandle::Win32(h) = wh.as_raw() {
                    win_native::register_main_hwnd(h.hwnd.get(), saved.enable_aero_snap);
                }
            }
            cx.new(PiliApp::new)
        })
        .expect("failed to open BiliPaw GPUI window");
        cx.activate(true);
    });
}
