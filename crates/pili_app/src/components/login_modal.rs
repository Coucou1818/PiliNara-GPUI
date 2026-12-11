use gpui::prelude::FluentBuilder;
use gpui::*;
use pili_bili::{QrPollState, QrSession};

use crate::state::PiliApp;

/// Miuix Frosted-Glass Bilibili Web QR Login & Account Profile Modal.
pub fn render_login_modal(app: &PiliApp, cx: &mut Context<PiliApp>) -> impl IntoElement {
    let t = &app.theme;
    let logged_in = app.user.is_login;

    let lp = app.anims.login_modal.value.clamp(0.0, 1.06);
    let slide = ((1.0 - lp.min(1.0)) * 20.0).max(0.0);

    div()
        .id("login-modal-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x0000008A))
        .opacity(lp.clamp(0.0, 1.0))
        .flex()
        .items_center()
        .justify_center()
        .pt(px(slide))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.close_login_modal(cx);
            }),
        )
        .child(
            div()
                .w(px(380.0))
                .p(px(22.0))
                .rounded(px(24.0))
                .bg(t.bg_surface)
                .border_1()
                .border_color(t.border_glass)
                .shadow_2xl()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(16.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                // Header
                .child(
                    div()
                        .w_full()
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
                                        .w(px(8.0))
                                        .h(px(8.0))
                                        .rounded_full()
                                        .bg(if logged_in {
                                            t.accent_green
                                        } else {
                                            t.accent_blue
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(15.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(t.text_primary)
                                        .child(if logged_in {
                                            "哔哩哔哩账号"
                                        } else {
                                            "哔哩哔哩扫码登录"
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .id("login-modal-close")
                                .w(px(28.0))
                                .h(px(28.0))
                                .rounded(px(9.0))
                                .hover(|s| s.bg(t.bg_card_hover))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(14.0))
                                .text_color(t.text_secondary)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_login_modal(cx);
                                }))
                                .child("×"),
                        ),
                )
                .child(div().w_full().h(px(1.0)).bg(t.border_subtle))
                .when(logged_in, |d| {
                    let avatar = app.user_avatar.clone();
                    let uname = app.user.uname.clone();
                    let lv = app.user.level;
                    let mid = app.user.mid;
                    let coins = app.user.coins;
                    let is_vip = app.user.vip_status == 1;

                    d.child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(14.0))
                            .child(
                                div()
                                    .w(px(72.0))
                                    .h(px(72.0))
                                    .rounded_full()
                                    .overflow_hidden()
                                    .bg(linear_gradient(
                                        135.0,
                                        linear_color_stop(t.accent_cyan, 0.0),
                                        linear_color_stop(t.accent_blue, 1.0),
                                    ))
                                    .border_2()
                                    .border_color(t.accent_blue)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when_some(avatar, |av, img_arc| {
                                        av.child(
                                            img(img_arc)
                                                .w_full()
                                                .h_full()
                                                .object_fit(ObjectFit::Cover),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap(px(5.0))
                                    .child(
                                        div()
                                            .text_size(px(17.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(t.text_primary)
                                            .child(uname),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .px(px(8.0))
                                                    .py(px(2.0))
                                                    .rounded(px(6.0))
                                                    .bg(t.accent_blue_soft)
                                                    .font_family(t.font_mono)
                                                    .text_size(px(11.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(t.accent_blue)
                                                    .child(format!("LV{lv}")),
                                            )
                                            .when(is_vip, |row| {
                                                row.child(
                                                    div()
                                                        .px(px(8.0))
                                                        .py(px(2.0))
                                                        .rounded(px(6.0))
                                                        .bg(rgba(0xFF5CA828))
                                                        .text_size(px(11.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(t.accent_pink)
                                                        .child("大会员 · 4K/杜比已解锁"),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .font_family(t.font_mono)
                                            .text_size(px(11.5))
                                            .text_color(t.text_muted)
                                            .child(format!("UID {mid} · 硬币 {coins:.1}")),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .px(px(14.0))
                                    .py(px(10.0))
                                    .rounded(px(14.0))
                                    .bg(t.bg_card)
                                    .border_1()
                                    .border_color(t.border_subtle)
                                    .text_size(px(12.0))
                                    .text_color(t.text_secondary)
                                    .child("会话已安全保存在本地 %LOCALAPPDATA%\\PiliNara-GPUI\\session.json，支持 1080P60 / 4K 与个性化推荐流。"),
                            )
                            .child(
                                div()
                                    .id("btn-logout")
                                    .w_full()
                                    .h(px(40.0))
                                    .rounded(px(13.0))
                                    .bg(rgba(0xE11D4822))
                                    .border_1()
                                    .border_color(rgba(0xE11D4855))
                                    .hover(|s| s.bg(rgba(0xE11D483A)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xFB7185))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.logout(cx);
                                    }))
                                    .child("退出当前账号"),
                            ),
                    )
                })
                .when(!logged_in, |d| {
                    let qr_opt = app.qr_session.clone();
                    let status = app.qr_poll_state.clone();
                    let (status_text, status_color) = match &status {
                        QrPollState::WaitingScan => {
                            ("请打开手机「哔哩哔哩」App 扫一扫登录".to_string(), t.text_secondary)
                        }
                        QrPollState::ScannedWaitConfirm => {
                            ("✓ 已扫码，请在手机端点击「确认登录」".to_string(), t.accent_cyan)
                        }
                        QrPollState::Expired => {
                            ("二维码已过期，请点击下方刷新".to_string(), rgb(0xFB7185).into())
                        }
                        QrPollState::Success => {
                            ("登录成功！正在同步账号信息...".to_string(), t.accent_green)
                        }
                        QrPollState::Error(msg) => (msg.clone(), rgb(0xFB7185).into()),
                    };

                    d.child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(14.0))
                            // Pure white squircle QR backing for instant phone camera recognition
                            .child(
                                div()
                                    .w(px(220.0))
                                    .h(px(220.0))
                                    .p(px(14.0))
                                    .rounded(px(20.0))
                                    .bg(rgb(0xFFFFFF))
                                    .shadow_md()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(match qr_opt {
                                        Some(qr) => canvas(
                                            move |_, _, _| {},
                                            move |bounds, _, window, _| {
                                                paint_qr_code(bounds, &qr, window);
                                            },
                                        )
                                        .size_full()
                                        .into_any_element(),
                                        None => div()
                                            .text_size(px(12.5))
                                            .text_color(rgb(0x5B6270))
                                            .child("正在生成登录二维码...")
                                            .into_any_element(),
                                    }),
                            )
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(10.0))
                                    .bg(t.bg_card)
                                    .border_1()
                                    .border_color(t.border_subtle)
                                    .text_size(px(12.0))
                                    .text_color(status_color)
                                    .child(status_text),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(t.text_muted)
                                    .child("登录后可解锁 1080P 60帧 / 4K 画质与个性化首页推荐"),
                            )
                            .child(
                                div()
                                    .id("btn-refresh-qr")
                                    .h(px(36.0))
                                    .px(px(18.0))
                                    .rounded(px(12.0))
                                    .bg(t.accent_blue)
                                    .hover(|s| s.bg(rgb(0x3B8BFF)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xFFFFFF))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.refresh_qr_session(cx);
                                    }))
                                    .child("↻ 刷新二维码"),
                            ),
                    )
                }),
        )
}

/// Renders crisp black QR code modules onto a white canvas via GPUI's native GPU quad painter.
fn paint_qr_code(bounds: Bounds<Pixels>, qr: &QrSession, window: &mut Window) {
    let n = qr.matrix_size;
    if n == 0 || qr.modules.len() != n * n {
        return;
    }
    let w: f32 = bounds.size.width.into();
    let h: f32 = bounds.size.height.into();
    let side = w.min(h);
    let cell = side / (n as f32);
    let x0: f32 = f32::from(bounds.origin.x) + (w - side) * 0.5;
    let y0: f32 = f32::from(bounds.origin.y) + (h - side) * 0.5;
    let dark = Hsla::from(rgb(0x0E1014));

    for row in 0..n {
        for col in 0..n {
            if qr.modules[row * n + col] {
                let qx = x0 + (col as f32) * cell;
                let qy = y0 + (row as f32) * cell;
                // Slightly overlap by 0.4px to avoid hairline subpixel gaps on HiDPI Windows
                let rect = Bounds::new(
                    point(px(qx), px(qy)),
                    size(px(cell + 0.4), px(cell + 0.4)),
                );
                window.paint_quad(fill(rect, dark));
            }
        }
    }
}
