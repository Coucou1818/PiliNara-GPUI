use std::sync::Arc;
use std::time::Duration;

use gpui::*;
use pili_bili::{format_duration, DanmakuEntry, QrPollState, UserProfile, BILI_REFERER, BILI_USER_AGENT};
use pili_mpv::build_edl_uri;

use crate::danmaku::{schedule_danmaku, ScheduledDanmaku};
use super::{comment_entry_to_item, feed_video_to_card, EpisodeItem, InputTarget, PiliApp, Route};

impl PiliApp {
    // ========================================================================
    // M3 Real Account Write Actions (Like / Coin / Fav / Follow / Send Danmaku)
    // ========================================================================

    pub fn toggle_like(&mut self, cx: &mut Context<Self>) {
        if !self.user.is_login {
            self.open_login_modal(cx);
            self.show_toast("请先扫码登录 B 站账号后再点赞", cx);
            return;
        }
        let Some(detail) = self.video_detail.as_mut() else {
            return;
        };
        let aid = detail.aid;
        let next = !self.liked;
        self.liked = next;
        if next {
            detail.likes = detail.likes.saturating_add(1);
        } else {
            detail.likes = detail.likes.saturating_sub(1);
        }
        cx.notify();

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.like_video(aid, next) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(()) => app.show_toast(if next { "👍 点赞成功" } else { "已取消点赞" }, cx),
                Err(e) => {
                    app.liked = !next;
                    app.show_toast(format!("点赞失败：{e}"), cx);
                }
            });
        })
        .detach();
    }

    pub fn send_coin(&mut self, cx: &mut Context<Self>) {
        if !self.user.is_login {
            self.open_login_modal(cx);
            self.show_toast("请先扫码登录 B 站账号后再投币", cx);
            return;
        }
        let Some(detail) = self.video_detail.as_mut() else {
            return;
        };
        let aid = detail.aid;
        self.coined = true;
        detail.coins = detail.coins.saturating_add(1);
        cx.notify();

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.coin_video(aid, 1) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(()) => {
                    app.liked = true;
                    app.show_toast("◎ 投币成功 (+1 硬币并点赞)", cx);
                }
                Err(e) => app.show_toast(format!("投币提示：{e}"), cx),
            });
        })
        .detach();
    }

    pub fn toggle_fav(&mut self, cx: &mut Context<Self>) {
        if !self.user.is_login {
            self.open_login_modal(cx);
            self.show_toast("请先扫码登录 B 站账号后再收藏", cx);
            return;
        }
        let Some(detail) = self.video_detail.as_mut() else {
            return;
        };
        let aid = detail.aid;
        let next = !self.faved;
        self.faved = next;
        if next {
            detail.favorites = detail.favorites.saturating_add(1);
        } else {
            detail.favorites = detail.favorites.saturating_sub(1);
        }
        cx.notify();

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.toggle_fav_video(aid, next) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(()) => app.show_toast(
                    if next {
                        "★ 已收藏至默认收藏夹"
                    } else {
                        "已从默认收藏夹移除"
                    },
                    cx,
                ),
                Err(e) => {
                    app.faved = !next;
                    app.show_toast(format!("收藏失败：{e}"), cx);
                }
            });
        })
        .detach();
    }

    pub fn toggle_follow(&mut self, cx: &mut Context<Self>) {
        if !self.user.is_login {
            self.open_login_modal(cx);
            self.show_toast("请先扫码登录 B 站账号后再关注 UP 主", cx);
            return;
        }
        let Some(detail) = self.video_detail.as_ref() else {
            return;
        };
        let fid = detail.up_mid;
        let up_name = detail.up_name.clone();
        let next = !self.followed;
        self.followed = next;
        cx.notify();

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.follow_user(fid, next) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(()) => app.show_toast(
                    if next {
                        format!("✓ 已关注 UP 主「{up_name}」")
                    } else {
                        format!("已取消关注「{up_name}」")
                    },
                    cx,
                ),
                Err(e) => {
                    app.followed = !next;
                    app.show_toast(format!("关注操作失败：{e}"), cx);
                }
            });
        })
        .detach();
    }

    pub fn focus_danmaku_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.input_target = InputTarget::DanmakuCompose;
        self.show_command_palette = false;
        self.anims.palette_modal.set_target(0.0);
        window.focus(&self.focus_handle);
        cx.notify();
    }

    pub fn submit_danmaku(&mut self, cx: &mut Context<Self>) {
        let text = format!("{}{}", self.danmaku_draft, self.danmaku_marked_text)
            .trim()
            .to_string();
        if text.is_empty() || self.danmaku_sending {
            return;
        }
        if !self.user.is_login {
            self.open_login_modal(cx);
            self.show_toast("请先扫码登录 B 站账号后再发送弹幕", cx);
            return;
        }
        let Some(detail) = self.video_detail.as_ref() else {
            self.show_toast("当前不是 B 站在线视频，无法发送弹幕", cx);
            return;
        };
        let aid = detail.aid;
        let cid = self
            .episodes
            .get(self.current_episode)
            .map(|e| e.cid)
            .filter(|&c| c > 0)
            .unwrap_or(detail.cid);
        let pos_sec = self.effective_pos_dur().0;
        let progress_ms = (pos_sec * 1000.0) as u64;

        self.danmaku_sending = true;
        self.danmaku_draft.clear();
        self.danmaku_marked_text.clear();
        cx.notify();

        let bili = Arc::clone(&self.bili);
        let msg_clone = text.clone();
        let accent_hex = self.theme.accent.secondary_hex();
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.send_danmaku(aid, cid, progress_ms, &msg_clone, accent_hex) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.danmaku_sending = false;
                match res {
                    Ok(()) => {
                        let entry = DanmakuEntry {
                            time_sec: pos_sec,
                            mode: 1,
                            font_size: 25,
                            color_rgb: accent_hex,
                            text: text.clone(),
                        };
                        let idx = app
                            .danmaku_entries
                            .partition_point(|d| d.time_sec <= entry.time_sec);
                        app.danmaku_entries.insert(idx, entry);
                        app.scheduled_danmaku.insert(
                            app.scheduled_danmaku
                                .partition_point(|d| d.time_sec <= pos_sec),
                            ScheduledDanmaku {
                                time_sec: pos_sec,
                                mode: 1,
                                color_rgb: accent_hex,
                                text: text.into(),
                                lane: 0,
                                duration_sec: 8.2,
                                est_width_px: 180.0,
                                merged_count: 1,
                            },
                        );
                        app.show_toast("✓ 弹幕已发射至 B 站！", cx);
                    }
                    Err(e) => {
                        app.danmaku_draft = text;
                        app.show_toast(format!("发送弹幕失败：{e}"), cx);
                    }
                }
            });
        })
        .detach();
    }

    // ========================================================================
    // Ultra-Fast Parallel Video Playback Pipeline (pili_bili -> pili_core -> pili_mpv)
    // ========================================================================

    pub fn open_video_card(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(card) = self.cards.get(idx).cloned() else {
            return;
        };
        self.current_video_idx = idx;
        if !card.bvid.is_empty() {
            self.open_bili_video_fast(card.bvid, card.cid, cx);
        } else {
            self.navigate(Route::Player, cx);
        }
    }

    pub fn open_bili_video(&mut self, bvid: String, cx: &mut Context<Self>) {
        self.open_bili_video_fast(bvid, 0, cx);
    }

    /// Launches PlayURL IMMEDIATELY in parallel with VideoDetail when `known_cid > 0`,
    /// cutting Bilibili cold start latency by eliminating serial network waterfalls!
    pub fn open_bili_video_fast(&mut self, bvid: String, known_cid: u64, cx: &mut Context<Self>) {
        self.open_bili_video_at(bvid, known_cid, 0.0, cx);
    }

    /// Opens a Bilibili video at an explicit resume timestamp (used by Watch History resume playback!).
    pub fn open_bili_video_at(
        &mut self,
        bvid: String,
        known_cid: u64,
        resume_sec: f64,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = None;
        self.active_pgc_season_id = None;
        self.active_pgc_episodes.clear();
        self.close_active_live(false);
        self.mpv.stop();
        if let Some(old) = self.video_frame_img.take() {
            self.pending_drop_frames.push(old);
        }
        self.play_generation = self.play_generation.wrapping_add(1);
        let gen = self.play_generation;

        self.current_bvid = Some(bvid.clone());
        self.current_episode = 0;
        self.play_data = None;
        self.selected_stream_idx = 0;
        self.show_quality_menu = false;
        self.show_audio_popover = false;
        self.anims.quality_popover.set_target(0.0);
        self.anims.audio_popover.set_target(0.0);
        self.player_loading = true;
        self.player_status = format!("⚡ 极速解析 {} 多 CDN 播放流...", bvid).into();
        self.liked = false;
        self.coined = false;
        self.faved = false;
        self.followed = false;
        self.danmaku_entries.clear();
        self.scheduled_danmaku.clear();
        self.comments.clear();
        self.comment_page = 1;
        self.comment_has_more = false;
        self.expanded_sub_rpid = None;
        self.sub_replies.clear();
        self.comment_reply_target = None;
        self.sponsor_segments.clear();
        self.skipped_sponsor_uuids.clear();
        self.active_sponsor_prompt = None;
        self.videoshot = None;
        self.videoshot_sprites.clear();
        self.videoshot_preview_img = None;
        self.webmask_timeline = crate::danmaku::WebMaskTimeline::default();
        self.ai_summary = None;
        self.ai_summary_error = None;
        self.subtitle_tracks.clear();
        self.last_player_mouse_move = std::time::Instant::now();
        self.anims.controls_alpha.set_target(1.0);
        self.navigate(Route::Player, cx);

        if resume_sec > 5.0 {
            self.show_toast(
                format!("已为您断点续播至 {}", super::format_time(resume_sec)),
                cx,
            );
        }

        // FAST PATH: if card already gave us `cid`, start PlayURL + Danmaku + SponsorBlock + VideoShot at t=0ms!
        let mut playurl_started = false;
        if known_cid > 0 {
            playurl_started = true;
            self.load_episode_media(bvid.clone(), known_cid, 300, resume_sec, gen, cx);
            self.spawn_player_m4_helpers(bvid.clone(), known_cid, gen, cx);
        }

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let bv = bvid.clone();
            let bili_det = Arc::clone(&bili);
            let detail_res = cx
                .background_executor()
                .spawn(async move { bili_det.fetch_video_detail(&bv) })
                .await;

            match detail_res {
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.play_generation != gen {
                            return;
                        }
                        app.player_loading = false;
                        app.player_status = format!("加载视频失败：{e}").into();
                        app.show_toast(format!("加载视频失败：{e}"), cx);
                    });
                }
                Ok(detail) => {
                    let cid = detail.cid;
                    let aid = detail.aid;
                    let up_mid = detail.up_mid;
                    let dur_sec = detail
                        .pages
                        .first()
                        .map(|p| p.duration_sec)
                        .unwrap_or(300);
                    let up_face = detail.up_face.clone();
                    let cover_url = detail.cover_url.clone();

                    let _ = this.update(cx, |app, cx| {
                        if app.play_generation != gen {
                            return;
                        }
                        app.episodes = detail
                            .pages
                            .iter()
                            .map(|p| EpisodeItem {
                                index: p.index,
                                cid: p.cid,
                                code: format!("P{}", p.index + 1).into(),
                                title: p.part_title.clone().into(),
                                duration: format_duration(p.duration_sec).into(),
                                duration_sec: p.duration_sec,
                            })
                            .collect();
                        if app.episodes.is_empty() {
                            app.episodes.push(EpisodeItem {
                                index: 0,
                                cid,
                                code: "P1".into(),
                                title: detail.title.clone().into(),
                                duration: format_duration(dur_sec).into(),
                                duration_sec: dur_sec,
                            });
                        }
                        app.video_detail = Some(detail);
                        app.ensure_avatar_loaded(&up_face, cx);
                        app.ensure_image_loaded(&cover_url, Some("@960w_540h_1c.webp"), cx);
                        // Only kick off PlayURL if fast path didn't already start with matching cid!
                        if !playurl_started || known_cid != cid {
                            app.load_episode_media(bvid.clone(), cid, dur_sec, resume_sec, gen, cx);
                            app.spawn_player_m4_helpers(bvid.clone(), cid, gen, cx);
                        }
                        cx.notify();
                    });

                    // Sync like/coin/fav/follow status if logged in
                    let bili_rel = Arc::clone(&bili);
                    let bv_rel = bvid.clone();
                    let this_rel = this.clone();
                    cx.spawn(async move |cx: &mut AsyncApp| {
                        let rel = cx
                            .background_executor()
                            .spawn(async move { bili_rel.fetch_video_relation(&bv_rel, aid, up_mid) })
                            .await;
                        let _ = this_rel.update(cx, |app, cx| {
                            if app.play_generation != gen {
                                return;
                            }
                            app.liked = rel.liked;
                            app.coined = rel.coins > 0;
                            app.faved = rel.favored;
                            app.followed = rel.following;
                            cx.notify();
                        });
                    })
                    .detach();

                    // Fetch comments (paged + pictures) and related videos in parallel without blocking playback
                    let bili_c = Arc::clone(&bili);
                    let this_c = this.clone();
                    cx.spawn(async move |cx: &mut AsyncApp| {
                        let res = cx
                            .background_executor()
                            .spawn(async move { bili_c.fetch_comments_paged(aid, true, 1) })
                            .await;
                        if let Ok((list, has_more)) = res {
                            let _ = this_c.update(cx, |app, cx| {
                                if app.play_generation != gen {
                                    return;
                                }
                                let pics: Vec<String> = list
                                    .iter()
                                    .flat_map(|c| c.pictures.iter().cloned())
                                    .collect();
                                app.comments = list.into_iter().map(comment_entry_to_item).collect();
                                app.comment_page = 1;
                                app.comment_has_more = has_more;
                                for p in pics {
                                    app.ensure_image_loaded(&p, Some("@320w_220h_1c.webp"), cx);
                                }
                                cx.notify();
                            });
                        }
                    })
                    .detach();

                    let bili_r = Arc::clone(&bili);
                    let bv_r = bvid.clone();
                    cx.spawn(async move |cx: &mut AsyncApp| {
                        let res = cx
                            .background_executor()
                            .spawn(async move { bili_r.fetch_related(&bv_r) })
                            .await;
                        if let Ok(list) = res {
                            let _ = this.update(cx, |app, cx| {
                                if app.play_generation != gen {
                                    return;
                                }
                                let urls: Vec<String> =
                                    list.iter().map(|v| v.cover_url.clone()).collect();
                                app.related_videos = list
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, v)| feed_video_to_card(1000 + i, v))
                                    .collect();
                                for u in urls {
                                    app.ensure_image_loaded(&u, Some("@480w_300h_1c.webp"), cx);
                                }
                                cx.notify();
                            });
                        }
                    })
                    .detach();
                }
            }
        })
        .detach();
    }

    fn load_episode_media(
        &mut self,
        bvid: String,
        cid: u64,
        dur_sec: u64,
        start_sec: f64,
        gen: u64,
        cx: &mut Context<Self>,
    ) {
        let bili_p = Arc::clone(&self.bili);
        let bv_p = bvid.clone();
        let pref_qn = self.preferred_qn;
        let pref_codec = self.preferred_codec.clone();
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili_p.fetch_playurl(&bv_p, cid, pref_qn) })
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.play_generation != gen {
                    return;
                }
                app.player_loading = false;
                match res {
                    Ok(play_data) => {
                        let default_idx = play_data.preferred_stream_idx(pref_qn, &pref_codec);
                        app.play_data = Some(play_data);
                        app.selected_stream_idx = default_idx;
                        app.start_current_stream(start_sec, cx);
                    }
                    Err(e) => {
                        app.player_status = format!("获取播放流失败：{e}").into();
                        app.show_toast(format!("获取播放流失败：{e}"), cx);
                    }
                }
            });
        })
        .detach();

        let bili_d = Arc::clone(&self.bili);
        let enable_merge = self.rust_core.enable_danmaku_mask;
        let dm_prefs = self.danmaku_prefs.clone();
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let (entries, curve) = bili_d.fetch_danmaku(cid, dur_sec)?;
                    let scheduled = schedule_danmaku(&entries, enable_merge, &dm_prefs);
                    Ok::<_, String>((entries, scheduled, curve))
                })
                .await;
            if let Ok((entries, scheduled, curve)) = res {
                let _ = this.update(cx, |app, cx| {
                    if app.play_generation != gen {
                        return;
                    }
                    app.danmaku_entries = entries;
                    app.scheduled_danmaku = scheduled;
                    app.sync_gpu_danmaku_ass();
                    if !curve.is_empty() {
                        app.density_curve = curve;
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn start_current_stream(&mut self, start_sec: f64, cx: &mut Context<Self>) {
        let Some(play_data) = self.play_data.as_ref() else {
            return;
        };

        let mut headers = vec![
            ("Referer".to_string(), BILI_REFERER.to_string()),
            ("User-Agent".to_string(), BILI_USER_AGENT.to_string()),
        ];
        let cookie = self.bili.cookie_header();
        if !cookie.is_empty() {
            headers.push(("Cookie".to_string(), cookie));
        }

        let use_proxy = self.rust_core.enable_stream_proxy && self.rust_core.proxy_port > 0;
        let title = self
            .video_detail
            .as_ref()
            .map(|d| d.title.clone())
            .or_else(|| self.current_bvid.clone())
            .unwrap_or_else(|| "Bilibili Video".into());

        let loudnorm_override = play_data
            .volume
            .as_ref()
            .filter(|v| v.is_valid())
            .map(|v| v.format_loudnorm_filter());

        if let Some(video_stream) = play_data.videos.get(self.selected_stream_idx) {
            let hint_hdr_dovi = video_stream.id == 125 || video_stream.id == 126;
            let v_url = if use_proxy {
                pili_core::register_proxy_stream_url(video_stream.urls.clone(), headers.clone())
                    .unwrap_or_else(|| video_stream.urls[0].clone())
            } else {
                video_stream.urls[0].clone()
            };

            let a_url = play_data.audios.first().map(|audio_stream| {
                if use_proxy {
                    pili_core::register_proxy_stream_url(audio_stream.urls.clone(), headers.clone())
                        .unwrap_or_else(|| audio_stream.urls[0].clone())
                } else {
                    audio_stream.urls[0].clone()
                }
            });

            let edl_uri = build_edl_uri(&v_url, a_url.as_deref());
            let stream_label = video_stream.label.clone();
            self.mpv.open_stream_ext(
                edl_uri,
                Some(title),
                start_sec,
                loudnorm_override,
                hint_hdr_dovi,
            );
            self.player_status = format!(
                "{} · {}{}",
                stream_label,
                if use_proxy {
                    "Rust 多 CDN 代理加速中"
                } else {
                    "直连播放"
                },
                if hint_hdr_dovi {
                    " · libplacebo 色调映射"
                } else {
                    ""
                }
            )
            .into();
            self.show_toast(
                format!(
                    "已开始播放：{stream_label}{}",
                    if hint_hdr_dovi {
                        "（已启用 libplacebo BT.2390 色调映射）"
                    } else {
                        ""
                    }
                ),
                cx,
            );
        } else if let Some(durl) = play_data.durl_fallback.first() {
            let play_uri = if use_proxy {
                pili_core::register_proxy_stream_url(vec![durl.clone()], headers)
                    .unwrap_or_else(|| durl.clone())
            } else {
                durl.clone()
            };
            self.mpv
                .open_stream(play_uri, Some(title), start_sec, loudnorm_override);
            self.player_status = "MP4 流播放中".into();
            cx.notify();
        } else {
            self.player_status = "该视频无可用播放流（可能需要登录大会员）".into();
            self.show_toast("未获取到可用播放流", cx);
        }
    }

    pub fn switch_quality(&mut self, stream_idx: usize, cx: &mut Context<Self>) {
        self.show_quality_menu = false;
        self.anims.quality_popover.set_target(0.0);
        let max_idx = self
            .play_data
            .as_ref()
            .map(|p| p.videos.len().saturating_sub(1))
            .unwrap_or(0);
        let next = stream_idx.min(max_idx);
        if next == self.selected_stream_idx && self.mpv_snap.has_media {
            cx.notify();
            return;
        }
        let cur_pos = self.effective_pos_dur().0;
        self.selected_stream_idx = next;
        self.start_current_stream(cur_pos, cx);
    }

    pub fn switch_episode(&mut self, ep_idx: usize, cx: &mut Context<Self>) {
        // Handle direct PGC Bangumi episode switching cleanly!
        if let Some(sid) = self.active_pgc_season_id {
            if !self.active_pgc_episodes.is_empty() && ep_idx < self.active_pgc_episodes.len() {
                let title = self
                    .video_detail
                    .as_ref()
                    .map(|d| d.title.split(" · ").next().unwrap_or(&d.title).to_string())
                    .unwrap_or_else(|| "番剧".into());
                let detail = pili_bili::BangumiDetail {
                    season_id: sid,
                    title,
                    cover: self
                        .video_detail
                        .as_ref()
                        .map(|d| d.cover_url.clone())
                        .unwrap_or_default(),
                    evaluate: self
                        .video_detail
                        .as_ref()
                        .map(|d| d.desc.clone())
                        .unwrap_or_default(),
                    rating: "9.5".into(),
                    areas: String::new(),
                    new_ep_desc: String::new(),
                    following: false,
                    episodes: self.active_pgc_episodes.clone(),
                };
                self.play_bangumi_episode(detail, ep_idx, cx);
                return;
            }
        }
        let Some(ep) = self.episodes.get(ep_idx).cloned() else {
            return;
        };
        self.current_episode = ep_idx;
        if let Some(bvid) = self.current_bvid.clone() {
            if ep.cid > 0 {
                self.play_generation = self.play_generation.wrapping_add(1);
                let gen = self.play_generation;
                self.player_loading = true;
                self.player_status = format!("切换至 {} {}...", ep.code, ep.title).into();
                self.load_episode_media(bvid.clone(), ep.cid, ep.duration_sec, 0.0, gen, cx);
                self.spawn_player_m4_helpers(bvid, ep.cid, gen, cx);
                cx.notify();
                return;
            }
        }
        self.demo_pos_sec = 0.0;
        cx.notify();
    }

    // ========================================================================
    // Bilibili Web QR Code Login Modal & Polling
    // ========================================================================

    pub fn open_login_modal(&mut self, cx: &mut Context<Self>) {
        self.show_login_modal = true;
        self.anims.login_modal.trigger_from(0.0, 1.0);
        self.show_command_palette = false;
        self.anims.palette_modal.set_target(0.0);
        self.input_target = InputTarget::None;
        if !self.user.is_login {
            self.refresh_qr_session(cx);
        } else {
            cx.notify();
        }
    }

    pub fn close_login_modal(&mut self, cx: &mut Context<Self>) {
        self.show_login_modal = false;
        self.anims.login_modal.set_target(0.0);
        self.qr_generation = self.qr_generation.wrapping_add(1);
        cx.notify();
    }

    pub fn refresh_qr_session(&mut self, cx: &mut Context<Self>) {
        self.qr_generation = self.qr_generation.wrapping_add(1);
        let gen = self.qr_generation;
        self.qr_session = None;
        self.qr_poll_state = QrPollState::WaitingScan;
        cx.notify();

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let bili_gen = Arc::clone(&bili);
            let qr_res = cx
                .background_executor()
                .spawn(async move { bili_gen.generate_qr() })
                .await;

            let session = match qr_res {
                Ok(s) => s,
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.qr_generation == gen {
                            app.qr_poll_state = QrPollState::Error(format!("生成二维码失败：{e}"));
                            cx.notify();
                        }
                    });
                    return;
                }
            };

            let key = session.qrcode_key.clone();
            let updated = this.update(cx, |app, cx| {
                if app.qr_generation != gen || !app.show_login_modal {
                    return false;
                }
                app.qr_session = Some(session);
                app.qr_poll_state = QrPollState::WaitingScan;
                cx.notify();
                true
            });
            if !matches!(updated, Ok(true)) {
                return;
            }

            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(2))
                    .await;

                let still_active = this
                    .read_with(cx, |app, _| app.show_login_modal && app.qr_generation == gen)
                    .unwrap_or(false);
                if !still_active {
                    break;
                }

                let bili_poll = Arc::clone(&bili);
                let key_c = key.clone();
                let st = cx
                    .background_executor()
                    .spawn(async move { bili_poll.poll_qr(&key_c) })
                    .await;

                match st {
                    QrPollState::Success => {
                        let bili_prof = Arc::clone(&bili);
                        let prof_res = cx
                            .background_executor()
                            .spawn(async move { bili_prof.fetch_user_profile() })
                            .await;
                        let _ = this.update(cx, |app, cx| {
                            app.qr_poll_state = QrPollState::Success;
                            app.show_login_modal = false;
                            app.anims.login_modal.set_target(0.0);
                            if let Ok(prof) = prof_res {
                                let name = prof.uname.clone();
                                let face = prof.face.clone();
                                app.user = prof;
                                if !face.is_empty() {
                                    app.fetch_user_avatar(face, cx);
                                }
                                app.show_toast(
                                    format!("欢迎回来，{name}！已解锁 1080P60 / 4K 与互动功能"),
                                    cx,
                                );
                            } else {
                                app.show_toast("扫码登录成功！", cx);
                            }
                            if app.route == Route::Dynamic {
                                app.load_dynamic_feed(true, cx);
                            } else {
                                app.load_home_feed(true, cx);
                            }
                        });
                        break;
                    }
                    QrPollState::Expired => {
                        let _ = this.update(cx, |app, cx| {
                            if app.qr_generation == gen {
                                app.qr_poll_state = QrPollState::Expired;
                                cx.notify();
                            }
                        });
                        break;
                    }
                    other => {
                        let _ = this.update(cx, |app, cx| {
                            if app.qr_generation == gen {
                                app.qr_poll_state = other;
                                cx.notify();
                            }
                        });
                    }
                }
            }
        })
        .detach();
    }

    pub fn logout(&mut self, cx: &mut Context<Self>) {
        self.bili.logout();
        self.user = UserProfile::default();
        if let Some(old) = self.user_avatar.take() {
            self.pending_drop_frames.push(old);
        }
        self.show_login_modal = false;
        self.anims.login_modal.set_target(0.0);
        self.show_toast("已退出哔哩哔哩账号", cx);
        self.load_home_feed(true, cx);
    }

}
