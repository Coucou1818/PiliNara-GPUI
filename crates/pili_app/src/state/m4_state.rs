use std::sync::Arc;
use std::time::Instant;

use gpui::*;
use image::{Frame, RgbaImage};
use pili_bili::{BangumiDetail, DynamicTab, VideoDetail, VideoPage};
use smallvec::SmallVec;

use crate::danmaku::{schedule_danmaku, WebMaskTimeline};

use super::{
    comment_entry_to_item, feed_video_to_card, format_time, CardContextMenu, EpisodeItem,
    InputTarget, LibraryTab, PiliApp, PlayerOsd, Route,
};

impl PiliApp {
    // ========================================================================
    // M4 Player OSD, Shortcuts, Controls Auto-Hide, Mini Player & VideoShot Preview
    // ========================================================================

    pub fn notify_player_mouse_move(&mut self, cx: &mut Context<Self>) {
        self.last_player_mouse_move = Instant::now();
        if self.anims.controls_alpha.target < 0.5 {
            self.anims.controls_alpha.set_target(1.0);
            cx.notify();
        }
    }

    pub fn show_osd(&mut self, text: impl Into<SharedString>, progress: Option<f32>, cx: &mut Context<Self>) {
        self.player_osd = Some(PlayerOsd {
            text: text.into(),
            progress,
            ticks: 75, // ~1.25s at 60Hz
        });
        cx.notify();
    }

    pub fn seek_relative(&mut self, delta_sec: f64, cx: &mut Context<Self>) {
        let (pos, dur) = self.effective_pos_dur();
        let target = (pos + delta_sec).clamp(0.0, dur.max(1.0));
        if self.mpv_snap.has_media {
            self.mpv.seek_absolute(target);
            self.mpv_snap.position_sec = target;
            self.mpv_snap.pos_updated_at = Some(Instant::now());
        } else {
            self.demo_pos_sec = target;
        }
        let sign = if delta_sec >= 0.0 { "+" } else { "" };
        self.show_osd(
            format!("{} {sign}{:.0}s · {}", if delta_sec >= 0.0 { "⏩" } else { "⏪" }, delta_sec, format_time(target)),
            Some((target / dur.max(1.0)) as f32),
            cx,
        );
    }

    pub fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        let muted = self.mpv.toggle_mute();
        self.mpv_snap.muted = muted;
        self.show_osd(
            if muted { "🔇 已静音" } else { "🔊 已取消静音" },
            Some(if muted { 0.0 } else { (self.mpv_snap.volume_pct / 400.0) as f32 }),
            cx,
        );
    }

    pub fn toggle_mini_player(&mut self, cx: &mut Context<Self>) {
        self.mini_player_mode = !self.mini_player_mode;
        crate::win_native::set_mini_pip_window(self.mini_player_mode);
        if self.mini_player_mode {
            self.theater_mode = true;
            self.anims.inspector_width.set_target(0.0);
            self.show_toast("已进入置顶迷你画中画模式（按 Alt+P 或点击还原）", cx);
        } else {
            self.theater_mode = false;
            self.anims.inspector_width.set_target(356.0);
            self.show_toast("已还原剧场播放视图", cx);
        }
    }

    pub fn update_seek_hover(&mut self, ratio: Option<f32>, cx: &mut Context<Self>) {
        self.seek_hover_ratio = ratio;
        let Some(r) = ratio else {
            cx.notify();
            return;
        };
        let (_, dur) = self.effective_pos_dur();
        let hover_sec = (r as f64) * dur.max(1.0);

        let Some(shot) = self.videoshot.as_ref() else {
            cx.notify();
            return;
        };
        let frame_idx = if !shot.index_sec.is_empty() {
            shot.index_sec
                .partition_point(|&t| (t as f64) <= hover_sec)
                .saturating_sub(1)
        } else {
            let per_sheet = (shot.img_x_len * shot.img_y_len) as usize;
            let total = (shot.images.len() * per_sheet).max(1);
            ((r as usize).min(total - 1)).max((r * total as f32) as usize).min(total - 1)
        };

        if self
            .videoshot_preview_img
            .as_ref()
            .map(|(i, _)| *i == frame_idx)
            .unwrap_or(false)
        {
            cx.notify();
            return;
        }

        let per_sheet = (shot.img_x_len * shot.img_y_len).max(1) as usize;
        let sheet_idx = frame_idx / per_sheet;
        let local_idx = frame_idx % per_sheet;
        let tile_x = (local_idx as u32) % shot.img_x_len;
        let tile_y = (local_idx as u32) / shot.img_x_len;
        let tw = shot.img_x_size;
        let th = shot.img_y_size;

        if let Some((sw, sh, bgra)) = self.videoshot_sprites.get(&sheet_idx) {
            let ox = tile_x * tw;
            let oy = tile_y * th;
            if ox + tw <= *sw && oy + th <= *sh {
                let mut tile = vec![0u8; (tw * th * 4) as usize];
                for row in 0..th {
                    let src_start = (((oy + row) * *sw + ox) * 4) as usize;
                    let dst_start = (row * tw * 4) as usize;
                    let len = (tw * 4) as usize;
                    if src_start + len <= bgra.len() {
                        tile[dst_start..dst_start + len]
                            .copy_from_slice(&bgra[src_start..src_start + len]);
                    }
                }
                if let Some(rgba) = RgbaImage::from_raw(tw, th, tile) {
                    let img = Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(rgba), 1)));
                    if let Some((_, old)) = self.videoshot_preview_img.replace((frame_idx, img)) {
                        self.pending_drop_frames.push(old);
                    }
                }
            }
        }
        cx.notify();
    }

    pub fn skip_active_sponsor_now(&mut self, cx: &mut Context<Self>) {
        let Some(seg) = self.active_sponsor_prompt.take() else {
            return;
        };
        self.skipped_sponsor_uuids.insert(seg.uuid.clone());
        let end = seg.end_sec;
        if self.mpv_snap.has_media {
            self.mpv.seek_absolute(end);
            self.mpv_snap.position_sec = end;
            self.mpv_snap.pos_updated_at = Some(Instant::now());
        } else {
            self.demo_pos_sec = end;
        }
        self.show_toast(
            format!("⏭ 空降助手：已跳过「{}」至 {}", seg.category_cn(), format_time(end)),
            cx,
        );
    }

    // ========================================================================
    // M4 Playback, Codec, HDR & Danmaku Preferences
    // ========================================================================

    pub fn set_hwdec_mode(&mut self, mode: &'static str, cx: &mut Context<Self>) {
        self.hwdec_mode = mode.to_string();
        self.mpv.set_hwdec(mode);
        self.mpv_snap.hwdec_pref = mode.to_string();
        self.save_settings();
        self.show_toast(format!("硬解模式已切换为「{mode}」"), cx);
    }

    pub fn set_preferred_qn(&mut self, qn: u32, cx: &mut Context<Self>) {
        self.preferred_qn = qn;
        self.save_settings();
        self.show_toast(format!("默认偏好画质已设为「{}」", pili_bili::quality_label(qn)), cx);
    }

    pub fn set_preferred_codec(&mut self, codec: &'static str, cx: &mut Context<Self>) {
        self.preferred_codec = codec.to_string();
        self.save_settings();
        self.show_toast(format!("优先视频编码已设为「{codec}」"), cx);
    }

    pub fn set_hdr_tonemap(&mut self, curve: &'static str, cx: &mut Context<Self>) {
        self.hdr_tonemap = curve.to_string();
        self.mpv.set_hdr_tonemap(curve);
        self.mpv_snap.hdr_tonemap_curve = curve.to_string();
        self.save_settings();
        self.show_toast(format!("HDR/杜比视界色调映射曲线已设为「{curve}」"), cx);
    }

    pub fn reschedule_danmaku_now(&mut self, cx: &mut Context<Self>) {
        self.scheduled_danmaku = schedule_danmaku(
            &self.danmaku_entries,
            self.rust_core.enable_danmaku_mask,
            &self.danmaku_prefs,
        );
        self.save_settings();
        cx.notify();
    }

    pub fn add_danmaku_block_keyword(&mut self, cx: &mut Context<Self>) {
        let kw = format!("{}{}", self.block_keyword_draft, self.block_keyword_marked)
            .trim()
            .to_string();
        self.block_keyword_draft.clear();
        self.block_keyword_marked.clear();
        if kw.is_empty() {
            return;
        }
        if !self.danmaku_prefs.block_keywords.contains(&kw) {
            self.danmaku_prefs.block_keywords.push(kw.clone());
            self.reschedule_danmaku_now(cx);
            self.show_toast(format!("已添加弹幕屏蔽词：「{kw}」"), cx);
        }
    }

    pub fn remove_danmaku_block_keyword(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.danmaku_prefs.block_keywords.len() {
            self.danmaku_prefs.block_keywords.remove(idx);
            self.reschedule_danmaku_now(cx);
        }
    }

    pub fn block_up_name(&mut self, up_name: String, cx: &mut Context<Self>) {
        if up_name.is_empty() {
            return;
        }
        if !self.blocked_ups.contains(&up_name) {
            self.blocked_ups.push(up_name.clone());
            self.save_settings();
        }
        self.cards.retain(|c| c.up_name.as_ref() != up_name);
        self.dynamic_cards.retain(|c| c.up_name.as_ref() != up_name);
        self.context_menu = None;
        self.show_toast(format!("已屏蔽 UP 主「{up_name}」（可在设置 → 外观与主题中解除）"), cx);
    }

    pub fn unblock_up_name(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.blocked_ups.len() {
            let name = self.blocked_ups.remove(idx);
            self.save_settings();
            self.show_toast(format!("已解除屏蔽「{name}」"), cx);
        }
    }

    // ========================================================================
    // M4 Personal Library: Watch History / Favorites / Watch Later
    // ========================================================================

    pub fn set_library_tab(&mut self, tab: LibraryTab, cx: &mut Context<Self>) {
        self.library_tab = tab;
        self.library_error = None;
        match tab {
            LibraryTab::History if self.history_items.is_empty() => self.load_history(false, cx),
            LibraryTab::Favorites if self.fav_folders.is_empty() => self.load_fav_folders(cx),
            LibraryTab::WatchLater if self.watch_later_cards.is_empty() => self.load_watch_later(cx),
            _ => cx.notify(),
        }
    }

    pub fn load_history(&mut self, load_more: bool, cx: &mut Context<Self>) {
        if self.history_loading {
            return;
        }
        let (max, view_at) = if load_more { self.history_cursor } else { (0, 0) };
        self.history_loading = true;
        self.library_error = None;
        cx.notify();

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_history(max, view_at) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.history_loading = false;
                match res {
                    Ok((items, nmax, nvat)) => {
                        app.history_cursor = (nmax, nvat);
                        let urls: Vec<String> = items.iter().map(|i| i.cover_url.clone()).collect();
                        if load_more {
                            app.history_items.extend(items);
                        } else {
                            app.history_items = items;
                        }
                        for u in urls {
                            app.ensure_image_loaded(&u, Some("@672w_420h_1c.webp"), cx);
                        }
                        cx.notify();
                    }
                    Err(e) => {
                        app.library_error = Some(e.into());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn delete_history(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(item) = self.history_items.get(idx).cloned() else {
            return;
        };
        self.history_items.remove(idx);
        cx.notify();
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.delete_history_item(&item.business, item.kid) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(()) => app.show_toast("已删除该条观看历史", cx),
                Err(e) => app.show_toast(format!("删除历史失败：{e}"), cx),
            });
        })
        .detach();
    }

    pub fn load_watch_later(&mut self, cx: &mut Context<Self>) {
        self.watch_later_loading = true;
        self.library_error = None;
        cx.notify();
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_watch_later() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.watch_later_loading = false;
                match res {
                    Ok(videos) => {
                        let urls: Vec<String> = videos.iter().map(|v| v.cover_url.clone()).collect();
                        app.watch_later_cards = videos
                            .into_iter()
                            .enumerate()
                            .map(|(i, v)| feed_video_to_card(i, v))
                            .collect();
                        for u in urls {
                            app.ensure_image_loaded(&u, Some("@672w_420h_1c.webp"), cx);
                        }
                        cx.notify();
                    }
                    Err(e) => {
                        app.library_error = Some(e.into());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn add_to_watch_later(&mut self, bvid: String, cx: &mut Context<Self>) {
        self.context_menu = None;
        if !self.user.is_login {
            self.open_login_modal(cx);
            return;
        }
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.add_watch_later(&bvid) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(()) => {
                    app.watch_later_cards.clear();
                    app.show_toast("✓ 已加入「稍后再看」", cx);
                }
                Err(e) => app.show_toast(format!("加入稍后再看失败：{e}"), cx),
            });
        })
        .detach();
    }

    pub fn remove_from_watch_later(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(card) = self.watch_later_cards.get(idx).cloned() else {
            return;
        };
        self.watch_later_cards.remove(idx);
        cx.notify();
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.remove_watch_later(card.aid) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(()) => app.show_toast("已移出稍后再看", cx),
                Err(e) => app.show_toast(format!("移出失败：{e}"), cx),
            });
        })
        .detach();
    }

    pub fn load_fav_folders(&mut self, cx: &mut Context<Self>) {
        self.fav_loading = true;
        self.library_error = None;
        cx.notify();
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_fav_folders() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.fav_loading = false;
                match res {
                    Ok(folders) => {
                        let first_id = folders.first().map(|f| f.id).unwrap_or(0);
                        app.fav_folders = folders;
                        if first_id > 0 {
                            app.select_fav_folder(first_id, cx);
                        } else {
                            cx.notify();
                        }
                    }
                    Err(e) => {
                        app.library_error = Some(e.into());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn select_fav_folder(&mut self, media_id: u64, cx: &mut Context<Self>) {
        self.selected_fav_id = media_id;
        self.fav_page = 1;
        self.load_fav_medias(false, cx);
    }

    pub fn load_fav_medias(&mut self, load_more: bool, cx: &mut Context<Self>) {
        if self.selected_fav_id == 0 {
            return;
        }
        let pn = if load_more { self.fav_page + 1 } else { 1 };
        let media_id = self.selected_fav_id;
        self.fav_loading = true;
        cx.notify();
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_fav_medias(media_id, pn) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.fav_loading = false;
                if app.selected_fav_id != media_id {
                    return;
                }
                match res {
                    Ok((videos, has_more)) => {
                        app.fav_page = pn;
                        app.fav_has_more = has_more;
                        let urls: Vec<String> = videos.iter().map(|v| v.cover_url.clone()).collect();
                        let start = if load_more { app.fav_cards.len() } else { 0 };
                        let mapped: Vec<_> = videos
                            .into_iter()
                            .enumerate()
                            .map(|(i, v)| feed_video_to_card(start + i, v))
                            .collect();
                        if load_more {
                            app.fav_cards.extend(mapped);
                        } else {
                            app.fav_cards = mapped;
                        }
                        for u in urls {
                            app.ensure_image_loaded(&u, Some("@672w_420h_1c.webp"), cx);
                        }
                        cx.notify();
                    }
                    Err(e) => {
                        app.library_error = Some(e.into());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    // ========================================================================
    // M4 UP Creator Space
    // ========================================================================

    pub fn open_up_space(&mut self, mid: u64, cx: &mut Context<Self>) {
        if mid == 0 {
            self.show_toast("未能识别该 UP 主 UID", cx);
            return;
        }
        self.context_menu = None;
        self.up_space_profile = None;
        self.up_space_cards.clear();
        self.up_space_page = 1;
        self.up_space_has_more = false;
        self.up_space_search.clear();
        self.up_space_marked.clear();
        self.up_space_loading = true;
        self.navigate(Route::UpSpace, cx);

        let bili_card = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili_card.fetch_up_card(mid) })
                .await;
            if let Ok(prof) = res {
                let face = prof.face.clone();
                let _ = this.update(cx, |app, cx| {
                    app.up_space_profile = Some(prof);
                    app.ensure_avatar_loaded(&face, cx);
                    cx.notify();
                });
            }
        })
        .detach();

        self.load_up_space_videos(mid, false, cx);
    }

    pub fn load_up_space_videos(&mut self, mid: u64, load_more: bool, cx: &mut Context<Self>) {
        let pn = if load_more { self.up_space_page + 1 } else { 1 };
        let kw = self.up_space_search.trim().to_string();
        self.up_space_loading = true;
        cx.notify();

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_up_videos(mid, pn, &kw) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.up_space_loading = false;
                match res {
                    Ok((videos, has_more)) => {
                        app.up_space_page = pn;
                        app.up_space_has_more = has_more;
                        let urls: Vec<String> = videos.iter().map(|v| v.cover_url.clone()).collect();
                        let start = if load_more { app.up_space_cards.len() } else { 0 };
                        let mapped: Vec<_> = videos
                            .into_iter()
                            .enumerate()
                            .map(|(i, v)| feed_video_to_card(start + i, v))
                            .collect();
                        if load_more {
                            app.up_space_cards.extend(mapped);
                        } else {
                            app.up_space_cards = mapped;
                        }
                        for u in urls {
                            app.ensure_image_loaded(&u, Some("@672w_420h_1c.webp"), cx);
                        }
                        cx.notify();
                    }
                    Err(e) => {
                        app.show_toast(format!("加载 UP 主投稿失败：{e}"), cx);
                    }
                }
            });
        })
        .detach();
    }

    pub fn toggle_up_space_follow(&mut self, cx: &mut Context<Self>) {
        if !self.user.is_login {
            self.open_login_modal(cx);
            return;
        }
        let Some(prof) = self.up_space_profile.as_mut() else {
            return;
        };
        let fid = prof.mid;
        let next = !prof.is_following;
        prof.is_following = next;
        let name = prof.uname.clone();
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
                        format!("✓ 已关注「{name}」")
                    } else {
                        format!("已取消关注「{name}」")
                    },
                    cx,
                ),
                Err(e) => app.show_toast(format!("关注操作失败：{e}"), cx),
            });
        })
        .detach();
    }

    // ========================================================================
    // M4 Rich Dynamic Sub-Tabs (All / Video / Draw & Forward / Bangumi)
    // ========================================================================

    pub fn set_dynamic_tab(&mut self, tab: DynamicTab, cx: &mut Context<Self>) {
        if self.dynamic_tab == tab {
            return;
        }
        self.dynamic_tab = tab;
        if tab == DynamicTab::Video {
            self.load_dynamic_feed(false, cx);
        } else {
            self.load_dynamic_rich(false, cx);
        }
    }

    pub fn load_dynamic_rich(&mut self, load_more: bool, cx: &mut Context<Self>) {
        self.dynamic_generation = self.dynamic_generation.wrapping_add(1);
        let gen = self.dynamic_generation;
        let tab = self.dynamic_tab;
        let mid = self.dynamic_selected_mid;
        let offset = if load_more {
            self.dynamic_offset.clone()
        } else {
            None
        };
        if load_more && offset.is_none() {
            return;
        }
        if load_more {
            self.dynamic_loading_more = true;
        } else {
            self.dynamic_loading = true;
            self.dynamic_error = None;
            self.dynamic_offset = None;
        }
        cx.notify();

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_dynamic_rich(tab, mid, offset.as_deref()) })
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.dynamic_generation != gen {
                    return;
                }
                app.dynamic_loading = false;
                app.dynamic_loading_more = false;
                match res {
                    Ok((items, next_offset)) => {
                        app.dynamic_offset = next_offset;
                        let mut avatar_urls = Vec::new();
                        let mut img_urls = Vec::new();
                        for it in &items {
                            if !it.author_face.is_empty() {
                                avatar_urls.push(it.author_face.clone());
                            }
                            let pic_suf = if it.images.len() <= 1 {
                                Some("@800w_500h_1c.webp")
                            } else {
                                Some("@540w_360h_1c.webp")
                            };
                            for p in it.images.iter().take(4) {
                                img_urls.push((p.clone(), pic_suf));
                            }
                            if let Some(v) = &it.video {
                                img_urls.push((v.cover_url.clone(), Some("@800w_500h_1c.webp")));
                            }
                            if let Some(v) = &it.orig_video {
                                img_urls.push((v.cover_url.clone(), Some("@672w_420h_1c.webp")));
                            }
                        }
                        if load_more {
                            app.dynamic_rich_items.extend(items);
                        } else {
                            app.dynamic_rich_items = items;
                        }
                        for u in avatar_urls {
                            app.ensure_avatar_loaded(&u, cx);
                        }
                        for (u, suf) in img_urls {
                            app.ensure_image_loaded(&u, suf, cx);
                        }
                        if app.dynamic_rich_items.is_empty() {
                            app.dynamic_error = Some("当前分类暂无最新动态".into());
                        }
                        cx.notify();
                    }
                    Err(e) => {
                        app.dynamic_error = Some(e.into());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    // ========================================================================
    // M4 Deep Comments v2 (Hot/New + Paging + Sub-Replies + Like + Post)
    // ========================================================================

    pub fn set_comment_sort(&mut self, sort_hot: bool, cx: &mut Context<Self>) {
        if self.comment_sort_hot == sort_hot {
            return;
        }
        self.comment_sort_hot = sort_hot;
        self.load_comments_page(false, cx);
    }

    pub fn load_comments_page(&mut self, load_more: bool, cx: &mut Context<Self>) {
        let Some(aid) = self.video_detail.as_ref().map(|d| d.aid).filter(|&a| a > 0) else {
            return;
        };
        let pn = if load_more { self.comment_page + 1 } else { 1 };
        let sort_hot = self.comment_sort_hot;
        self.comment_loading = true;
        cx.notify();

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_comments_paged(aid, sort_hot, pn) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.comment_loading = false;
                if let Ok((entries, has_more)) = res {
                    app.comment_page = pn;
                    app.comment_has_more = has_more;
                    let mut pic_urls = Vec::new();
                    for e in &entries {
                        for p in &e.pictures {
                            pic_urls.push(p.clone());
                        }
                    }
                    let items: Vec<_> = entries.into_iter().map(comment_entry_to_item).collect();
                    if load_more {
                        app.comments.extend(items);
                    } else {
                        app.comments = items;
                    }
                    for p in pic_urls {
                        app.ensure_image_loaded(&p, Some("@320w_220h_1c.webp"), cx);
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn toggle_sub_replies(&mut self, root_rpid: u64, cx: &mut Context<Self>) {
        if self.expanded_sub_rpid == Some(root_rpid) {
            self.expanded_sub_rpid = None;
            self.sub_replies.clear();
            cx.notify();
            return;
        }
        let Some(aid) = self.video_detail.as_ref().map(|d| d.aid).filter(|&a| a > 0) else {
            return;
        };
        self.expanded_sub_rpid = Some(root_rpid);
        self.sub_replies.clear();
        self.sub_replies_loading = true;
        cx.notify();

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_sub_replies(aid, root_rpid, 1) })
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.expanded_sub_rpid != Some(root_rpid) {
                    return;
                }
                app.sub_replies_loading = false;
                if let Ok(entries) = res {
                    app.sub_replies = entries.into_iter().map(comment_entry_to_item).collect();
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_comment_like(&mut self, rpid: u64, cx: &mut Context<Self>) {
        if !self.user.is_login {
            self.open_login_modal(cx);
            return;
        }
        let Some(aid) = self.video_detail.as_ref().map(|d| d.aid).filter(|&a| a > 0) else {
            return;
        };
        let mut next_like = true;
        if let Some(c) = self.comments.iter_mut().find(|c| c.rpid == rpid) {
            c.liked = !c.liked;
            next_like = c.liked;
            if c.liked {
                c.likes_count = c.likes_count.saturating_add(1);
            } else {
                c.likes_count = c.likes_count.saturating_sub(1);
            }
            c.likes = pili_bili::format_count(c.likes_count).into();
        }
        cx.notify();
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.like_comment(aid, rpid, next_like) })
                .await;
            if let Err(e) = res {
                let _ = this.update(cx, |app, cx| app.show_toast(format!("评论点赞失败：{e}"), cx));
            }
        })
        .detach();
    }

    pub fn focus_comment_input(
        &mut self,
        reply_target: Option<(u64, u64, SharedString)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.comment_reply_target = reply_target;
        self.input_target = InputTarget::CommentCompose;
        self.show_command_palette = false;
        window.focus(&self.focus_handle);
        cx.notify();
    }

    pub fn submit_comment(&mut self, cx: &mut Context<Self>) {
        let msg = format!("{}{}", self.comment_draft, self.comment_marked_text)
            .trim()
            .to_string();
        if msg.is_empty() {
            return;
        }
        if !self.user.is_login {
            self.open_login_modal(cx);
            return;
        }
        let Some(aid) = self.video_detail.as_ref().map(|d| d.aid).filter(|&a| a > 0) else {
            return;
        };
        let (root, parent) = self
            .comment_reply_target
            .as_ref()
            .map(|(r, p, _)| (*r, *p))
            .unwrap_or((0, 0));
        self.comment_draft.clear();
        self.comment_marked_text.clear();
        self.comment_reply_target = None;
        cx.notify();

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.post_comment(aid, &msg, root, parent) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(entry) => {
                    let item = comment_entry_to_item(entry);
                    if root > 0 && app.expanded_sub_rpid == Some(root) {
                        app.sub_replies.insert(0, item);
                    } else {
                        app.comments.insert(0, item);
                    }
                    app.show_toast("✓ 评论已发布", cx);
                }
                Err(e) => app.show_toast(format!("发表评论失败：{e}"), cx),
            });
        })
        .detach();
    }

    // ========================================================================
    // M4 Bangumi / PGC Direct Detail Modal, Follow & Direct Playback
    // ========================================================================

    pub fn open_bangumi_detail(&mut self, season_id: u64, cx: &mut Context<Self>) {
        if season_id == 0 {
            return;
        }
        self.bangumi_modal_loading = true;
        self.active_bangumi_modal = None;
        cx.notify();

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_bangumi_detail(season_id) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.bangumi_modal_loading = false;
                match res {
                    Ok(detail) => {
                        let cover = detail.cover.clone();
                        app.active_bangumi_modal = Some(detail);
                        app.ensure_image_loaded(&cover, Some("@420w_560h_1c.webp"), cx);
                        cx.notify();
                    }
                    Err(e) => app.show_toast(format!("获取番剧正片失败：{e}"), cx),
                }
            });
        })
        .detach();
    }

    pub fn toggle_follow_active_bangumi(&mut self, cx: &mut Context<Self>) {
        if !self.user.is_login {
            self.open_login_modal(cx);
            return;
        }
        let Some(modal) = self.active_bangumi_modal.as_mut() else {
            return;
        };
        let sid = modal.season_id;
        let next = !modal.following;
        modal.following = next;
        cx.notify();
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.toggle_follow_bangumi(sid, next) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(()) => app.show_toast(if next { "★ 追番成功" } else { "已取消追番" }, cx),
                Err(e) => app.show_toast(format!("追番失败：{e}"), cx),
            });
        })
        .detach();
    }

    pub fn play_bangumi_episode(&mut self, detail: BangumiDetail, ep_idx: usize, cx: &mut Context<Self>) {
        let Some(ep) = detail.episodes.get(ep_idx).cloned() else {
            return;
        };
        self.active_bangumi_modal = None;
        self.active_pgc_season_id = Some(detail.season_id);
        self.active_pgc_episodes = detail.episodes.clone();
        self.close_active_live(false);
        self.mpv.stop();
        self.play_generation = self.play_generation.wrapping_add(1);
        let gen = self.play_generation;

        self.current_bvid = if ep.bvid.is_empty() {
            None
        } else {
            Some(ep.bvid.clone())
        };
        self.current_episode = ep_idx;
        self.episodes = detail
            .episodes
            .iter()
            .enumerate()
            .map(|(i, e)| EpisodeItem {
                index: i,
                cid: e.cid,
                code: format!("第{}话", e.title).into(),
                title: if e.long_title.is_empty() {
                    format!("{} {}", detail.title, e.title)
                } else {
                    e.long_title.clone()
                }
                .into(),
                duration: pili_bili::format_duration(e.duration_sec).into(),
                duration_sec: e.duration_sec,
            })
            .collect();

        self.video_detail = Some(VideoDetail {
            bvid: ep.bvid.clone(),
            aid: ep.aid,
            cid: ep.cid,
            title: format!("{} · 第{}话 {}", detail.title, ep.title, ep.long_title),
            desc: detail.evaluate.clone(),
            cover_url: detail.cover.clone(),
            up_name: "哔哩哔哩番剧".into(),
            up_mid: 0,
            up_face: String::new(),
            views: 0,
            danmaku_count: 0,
            likes: 0,
            coins: 0,
            favorites: 0,
            shares: 0,
            pubdate: 0,
            pages: vec![VideoPage {
                index: ep_idx,
                cid: ep.cid,
                part_title: ep.long_title.clone(),
                duration_sec: ep.duration_sec,
            }],
        });

        self.player_loading = true;
        self.player_status = format!("⚡ 正在拉取番剧 PGC 流：{} 第{}话...", detail.title, ep.title).into();
        self.navigate(Route::Player, cx);

        let bili = Arc::clone(&self.bili);
        let ep_id = ep.ep_id;
        let cid = ep.cid;
        let dur_sec = ep.duration_sec.max(300);
        let pref_qn = self.preferred_qn;
        let pref_codec = self.preferred_codec.clone();
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_pgc_playurl(ep_id, cid, pref_qn) })
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.play_generation != gen {
                    return;
                }
                app.player_loading = false;
                match res {
                    Ok(play_data) => {
                        let idx = play_data.preferred_stream_idx(pref_qn, &pref_codec);
                        app.play_data = Some(play_data);
                        app.selected_stream_idx = idx;
                        app.start_current_stream(0.0, cx);
                    }
                    Err(e) => {
                        app.player_status = format!("番剧流加载失败：{e}").into();
                        app.show_toast(format!("番剧播放失败：{e}"), cx);
                    }
                }
            });
        })
        .detach();

        // Also fetch danmaku + comments for this episode!
        let bili_dm = Arc::clone(&self.bili);
        let enable_merge = self.rust_core.enable_danmaku_mask;
        let dm_prefs = self.danmaku_prefs.clone();
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let (entries, curve) = bili_dm.fetch_danmaku(cid, dur_sec)?;
                    let sched = schedule_danmaku(&entries, enable_merge, &dm_prefs);
                    Ok::<_, String>((entries, sched, curve))
                })
                .await;
            if let Ok((entries, sched, curve)) = res {
                let _ = this.update(cx, |app, cx| {
                    if app.play_generation != gen {
                        return;
                    }
                    app.danmaku_entries = entries;
                    app.scheduled_danmaku = sched;
                    if !curve.is_empty() {
                        app.density_curve = curve;
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    // ========================================================================
    // M4 Auxiliary Loaders: SponsorBlock, VideoShot, WebMask, Cache, Version
    // ========================================================================

    pub(super) fn spawn_player_m4_helpers(
        &mut self,
        bvid: String,
        cid: u64,
        gen: u64,
        cx: &mut Context<Self>,
    ) {
        // 1. SponsorBlock
        if self.enable_sponsorblock && !bvid.is_empty() {
            let bili_sb = Arc::clone(&self.bili);
            let bv_sb = bvid.clone();
            cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
                let segs = cx
                    .background_executor()
                    .spawn(async move { bili_sb.fetch_sponsor_segments(&bv_sb) })
                    .await;
                if !segs.is_empty() {
                    let _ = this.update(cx, |app, cx| {
                        if app.play_generation == gen {
                            app.sponsor_segments = segs;
                            cx.notify();
                        }
                    });
                }
            })
            .detach();
        }

        // 2. VideoShot hover preview sprites
        if !bvid.is_empty() && cid > 0 {
            let bili_vs = Arc::clone(&self.bili);
            let bv_vs = bvid.clone();
            cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
                let bili_fetch = Arc::clone(&bili_vs);
                let shot_opt = cx
                    .background_executor()
                    .spawn(async move { bili_fetch.fetch_videoshot(&bv_vs, cid) })
                    .await;
                if let Some(shot) = shot_opt {
                    let first_url = shot.images.first().cloned();
                    let _ = this.update(cx, |app, cx| {
                        if app.play_generation == gen {
                            app.videoshot = Some(shot);
                            cx.notify();
                        }
                    });
                    // Pre-decode first sprite sheet into BGRA for instant zero-lag hover thumbnails!
                    if let Some(url) = first_url {
                        let bili_img = Arc::clone(&bili_vs);
                        let img_res = cx
                            .background_executor()
                            .spawn(async move { bili_img.fetch_image_bgra(&url, None) })
                            .await;
                        if let Ok((w, h, bgra)) = img_res {
                            let _ = this.update(cx, |app, cx| {
                                if app.play_generation == gen {
                                    app.videoshot_sprites.insert(0, (w, h, bgra));
                                    cx.notify();
                                }
                            });
                        }
                    }
                }
            })
            .detach();
        }

        // 3. WebMask portrait anti-block timeline (powered by `pili_core::danmaku_mask`)
        if self.enable_webmask && !bvid.is_empty() && cid > 0 {
            let bili_wm = Arc::clone(&self.bili);
            let bv_wm = bvid;
            cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
                let tl = cx
                    .background_executor()
                    .spawn(async move {
                        let bytes = bili_wm.fetch_webmask_segment_bytes(&bv_wm, cid)?;
                        let timeline = WebMaskTimeline::from_webmask_bytes(&bytes);
                        if timeline.is_active() {
                            Some(timeline)
                        } else {
                            None
                        }
                    })
                    .await;
                if let Some(timeline) = tl {
                    let _ = this.update(cx, |app, cx| {
                        if app.play_generation == gen {
                            app.webmask_timeline = timeline;
                            cx.notify();
                        }
                    });
                }
            })
            .detach();
        }
    }

    pub fn open_card_context_menu(
        &mut self,
        x: f32,
        y: f32,
        bvid: String,
        aid: u64,
        cid: u64,
        title: SharedString,
        up_name: SharedString,
        up_mid: u64,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = Some(CardContextMenu {
            x,
            y,
            bvid,
            aid,
            cid,
            title,
            up_name,
            up_mid,
        });
        cx.notify();
    }

    pub fn open_lightbox(&mut self, url: String, cx: &mut Context<Self>) {
        self.ensure_image_loaded(&url, None, cx);
        self.lightbox_url = Some(url);
        cx.notify();
    }

    pub fn clear_image_and_temp_cache(&mut self, cx: &mut Context<Self>) {
        let count = self.cover_cache.len();
        for (_, img) in self.cover_cache.drain() {
            self.pending_drop_frames.push(img);
        }
        self.cover_order.clear();
        self.cover_loaded_at.clear();
        self.videoshot_sprites.clear();
        let mut removed_tmp = 0usize;
        if let Ok(rd) = std::fs::read_dir(&self.download_dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|s| s.to_str()) == Some("m4s") {
                    if std::fs::remove_file(&p).is_ok() {
                        removed_tmp += 1;
                    }
                }
            }
        }
        self.show_toast(
            format!("已清理 {count} 张内存图片缓存与 {removed_tmp} 个临时下载分片"),
            cx,
        );
    }

    pub fn check_latest_version(&mut self, cx: &mut Context<Self>) {
        if self.checking_version {
            return;
        }
        self.checking_version = true;
        self.latest_version_msg = Some("正在连接 GitHub 检查最新版本...".into());
        cx.notify();
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.check_latest_github_version() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.checking_version = false;
                match res {
                    Ok(msg) => {
                        app.latest_version_msg = Some(msg.clone().into());
                        app.show_toast(msg, cx);
                    }
                    Err(e) => {
                        app.latest_version_msg = Some(e.clone().into());
                        app.show_toast(e, cx);
                    }
                }
            });
        })
        .detach();
    }

    /// Computes smooth 180ms cover fade-in alpha (BiliPai polish).
    pub fn cover_alpha(&self, url: &str) -> f32 {
        if url.is_empty() {
            return 1.0;
        }
        match self.cover_loaded_at.get(url) {
            Some(at) => (at.elapsed().as_secs_f32() / 0.18).clamp(0.0, 1.0),
            None => 0.92,
        }
    }

    /// Computes responsive grid column count based on current window width.
    pub fn adaptive_grid_cols(&self, window: &Window, minus_sidebar: bool) -> u16 {
        let w: f32 = window.viewport_size().width.into();
        let eff = if minus_sidebar { w - 130.0 } else { w };
        if eff >= 1660.0 {
            5
        } else if eff >= 1120.0 {
            4
        } else {
            3
        }
    }
}
