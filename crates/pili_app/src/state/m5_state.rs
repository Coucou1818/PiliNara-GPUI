use std::path::PathBuf;
use std::sync::Arc;

use gpui::*;
use serde::{Deserialize, Serialize};

use crate::anime4k::{anime4k_preset_label, resolve_glsl_shaders, write_danmaku_ass};
use crate::backup::{export_zip_backup, import_zip_backup, webdav_download, webdav_upload};
use crate::state::{format_time, PiliApp, Route};
use crate::theme::{storage_dir, MiuixTheme, NavLayout, ThemeMode};
use crate::win_native::{self, NativeCommand};

/// Timestamped user note persisted to `storage_dir()/notes.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoNote {
    pub bvid: String,
    pub timestamp_sec: f64,
    pub content: String,
}

/// Content filter hit log persisted to `storage_dir()/filter_logs.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilterHitLog {
    pub kind: String,
    pub target: String,
    pub reason: String,
}

pub fn load_notes_from_disk() -> Vec<VideoNote> {
    std::fs::read_to_string(storage_dir().join("notes.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_notes_to_disk(notes: &[VideoNote]) {
    if let Ok(json) = serde_json::to_string_pretty(notes) {
        let _ = std::fs::write(storage_dir().join("notes.json"), json);
    }
}

pub fn load_filter_logs_from_disk() -> Vec<FilterHitLog> {
    std::fs::read_to_string(storage_dir().join("filter_logs.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_filter_logs_to_disk(logs: &[FilterHitLog]) {
    if let Ok(json) = serde_json::to_string_pretty(logs) {
        let _ = std::fs::write(storage_dir().join("filter_logs.json"), json);
    }
}

impl PiliApp {
    // ========================================================================
    // M5-A: Theme Mode (FollowSystem/Light/Dark), Ambient Backdrop & Nav Layout
    // ========================================================================

    pub fn set_theme_mode(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        let is_dark = mode.resolve_dark();
        self.theme = MiuixTheme::build_full(
            mode,
            is_dark,
            self.theme.accent,
            self.theme.liquid_tint,
            self.theme.use_ambient_backdrop,
        );
        self.anims.set_switch("sw-dark-mode", is_dark);
        self.save_settings();
        self.show_toast(format!("已切换外观：{}", mode.label()), cx);
    }

    pub fn set_nav_layout(&mut self, layout: NavLayout, cx: &mut Context<Self>) {
        self.nav_layout = layout;
        self.save_settings();
        self.show_toast(format!("导航停靠已切换为：{}", layout.label()), cx);
    }

    pub fn toggle_nav_collapsed(&mut self, cx: &mut Context<Self>) {
        self.nav_collapsed = !self.nav_collapsed;
        self.anims.set_switch("sw-nav-collapse", self.nav_collapsed);
        self.anims
            .nav_rail_width
            .set_target(if self.nav_collapsed { 64.0 } else { 180.0 });
        self.save_settings();
        cx.notify();
    }

    pub fn toggle_ambient_backdrop(&mut self, cx: &mut Context<Self>) {
        let next = !self.theme.use_ambient_backdrop;
        self.theme = MiuixTheme::build_full(
            self.theme.theme_mode,
            self.theme.is_dark,
            self.theme.accent,
            self.theme.liquid_tint,
            next,
        );
        self.anims.set_switch("sw-ambient-bg", next);
        self.save_settings();
        cx.notify();
    }

    pub fn restore_login_banner(&mut self, cx: &mut Context<Self>) {
        self.dismiss_login_banner = false;
        self.save_settings();
        self.show_toast("已重新显示首页登录引导横幅", cx);
    }

    // ========================================================================
    // M5-B: 「听视频」Audio-Only Podcast Mode & Native Tray/SMTC Command Bridge
    // ========================================================================

    pub fn enter_listen_mode(&mut self, cx: &mut Context<Self>) {
        self.mpv.set_audio_only(true);
        self.mpv_snap.audio_only = true;
        if self.listen_queue.is_empty() && !self.cards.is_empty() {
            self.listen_queue = self.cards.iter().take(12).cloned().collect();
        }
        self.navigate(Route::Listen, cx);
        self.show_toast("已进入「听视频」纯音频省电模式（vid=no）", cx);
    }

    pub fn enqueue_listen_card(&mut self, bvid: String, cid: u64, title: SharedString, up_name: SharedString, up_mid: u64, cx: &mut Context<Self>) {
        let card = crate::state::VideoCardItem {
            id: self.listen_queue.len(),
            bvid: bvid.clone(),
            aid: 0,
            cid,
            title: title.clone(),
            up_name,
            up_mid,
            views: 0,
            pubdate: 0,
            views_text: "".into(),
            danmaku_text: "".into(),
            date_text: "".into(),
            duration_text: "--:--".into(),
            badge: "听视频".into(),
            category: "全部",
            cover_url: String::new(),
            fallback_cover: crate::covers::generate_cover(self.listen_queue.len() % 8, 320, 200),
        };
        if !self.listen_queue.iter().any(|c| c.bvid == bvid) {
            self.listen_queue.push(card);
        }
        self.show_toast(format!("已加入听视频队列：{title}"), cx);
    }

    pub fn seed_listen_queue_from_feed(&mut self, cx: &mut Context<Self>) {
        let mut added = 0usize;
        for c in &self.cards {
            if !c.bvid.is_empty() && !self.listen_queue.iter().any(|e| e.bvid == c.bvid) {
                self.listen_queue.push(c.clone());
                added += 1;
                if added >= 12 {
                    break;
                }
            }
        }
        self.show_toast(format!("已从推荐流导入 {added} 条音频到播客队列"), cx);
    }

    pub fn play_listen_queue_idx(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(card) = self.listen_queue.get(idx).cloned() else {
            return;
        };
        self.listen_queue_idx = idx;
        self.mpv.set_audio_only(true);
        self.mpv_snap.audio_only = true;
        if !card.bvid.is_empty() {
            self.open_bili_video_audio_only(card.bvid, card.cid, cx);
        }
    }

    pub fn listen_play_next(&mut self, cx: &mut Context<Self>) {
        if self.listen_queue.is_empty() {
            if self.current_episode + 1 < self.episodes.len() {
                self.switch_episode(self.current_episode + 1, cx);
            }
            return;
        }
        let next = (self.listen_queue_idx + 1) % self.listen_queue.len();
        self.play_listen_queue_idx(next, cx);
    }

    pub fn listen_play_prev(&mut self, cx: &mut Context<Self>) {
        if self.listen_queue.is_empty() {
            if self.current_episode > 0 {
                self.switch_episode(self.current_episode - 1, cx);
            }
            return;
        }
        let prev = if self.listen_queue_idx == 0 {
            self.listen_queue.len() - 1
        } else {
            self.listen_queue_idx - 1
        };
        self.play_listen_queue_idx(prev, cx);
    }

    pub fn remove_listen_queue(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.listen_queue.len() {
            self.listen_queue.remove(idx);
            if self.listen_queue_idx >= self.listen_queue.len() && self.listen_queue_idx > 0 {
                self.listen_queue_idx -= 1;
            }
            cx.notify();
        }
    }

    pub fn listen_set_sleep_timer(&mut self, mins: u32, cx: &mut Context<Self>) {
        self.listen_sleep_total_mins = mins;
        if mins == 0 {
            self.listen_sleep_remaining_secs = None;
            self.show_toast("已取消定时关闭", cx);
        } else {
            self.listen_sleep_remaining_secs = Some(mins * 60);
            self.show_toast(format!("已开启定时关闭：{mins} 分钟后自动暂停"), cx);
        }
    }

    pub fn open_bili_video_audio_only(&mut self, bvid: String, cid: u64, cx: &mut Context<Self>) {
        let bili = Arc::clone(&self.bili);
        let qn = 80; // Audio-only podcast doesn't need 4K video track
        let codec = self.preferred_codec.clone();
        self.current_bvid = Some(bvid.clone());
        self.mpv.set_audio_only(true);
        self.mpv_snap.audio_only = true;
        self.show_toast(format!("正在加载纯音频：{bvid}"), cx);

        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let bvid_c = bvid.clone();
            let res = cx
                .background_executor()
                .spawn(async move {
                    let detail = bili.fetch_video_detail(&bvid_c)?;
                    let eff_cid = if cid > 0 { cid } else { detail.cid };
                    let play = bili.fetch_playurl(&bvid_c, eff_cid, qn)?;
                    Ok::<_, String>((detail, play))
                })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok((detail, play)) => {
                    let title = detail.title.clone();
                    let audio_url = play.audios.first().and_then(|s| s.urls.first().cloned());
                    let stream_url = audio_url.unwrap_or_else(|| {
                        let idx = play.preferred_stream_idx(qn, &codec);
                        play.videos
                            .get(idx)
                            .and_then(|s| s.urls.first().cloned())
                            .or_else(|| play.durl_fallback.first().cloned())
                            .unwrap_or_default()
                    });
                    if !stream_url.is_empty() {
                        let loudnorm = play.volume.as_ref().and_then(|m| {
                            if m.is_valid() {
                                Some(m.format_loudnorm_filter())
                            } else {
                                None
                            }
                        });
                        app.mpv.open_stream_ext(stream_url, Some(title.clone()), 0.0, loudnorm, false);
                        app.video_detail = Some(detail);
                        app.play_data = Some(play);
                        app.show_toast(format!("♫ 正在收听：{title}"), cx);
                    }
                    cx.notify();
                }
                Err(e) => app.show_toast(format!("音频加载失败：{e}"), cx),
            });
        })
        .detach();
    }

    pub fn handle_native_commands(&mut self, cx: &mut Context<Self>) {
        for cmd in win_native::drain_commands() {
            match cmd {
                NativeCommand::ShowWindow => {
                    cx.notify();
                }
                NativeCommand::TogglePlayPause => self.toggle_play_pause(cx),
                NativeCommand::Play => {
                    self.mpv.set_pause(false);
                    self.mpv_snap.playing = true;
                    cx.notify();
                }
                NativeCommand::Pause => {
                    self.mpv.set_pause(true);
                    self.mpv_snap.playing = false;
                    cx.notify();
                }
                NativeCommand::Next => self.listen_play_next(cx),
                NativeCommand::Prev => self.listen_play_prev(cx),
                NativeCommand::OpenListenMode => self.enter_listen_mode(cx),
                NativeCommand::QuitApp => {
                    win_native::shutdown_tray();
                    self.save_settings();
                    self.mpv.stop();
                    std::process::exit(0);
                }
            }
        }
    }

    // ========================================================================
    // M5-C: Weekly Must-Watch, AI Summary, Notes, Subtitles, Messages, Filter Logs, Backup
    // ========================================================================

    pub fn load_weekly_list(&mut self, force: bool, cx: &mut Context<Self>) {
        if !force && !self.weekly_series.is_empty() {
            return;
        }
        let bili = Arc::clone(&self.bili);
        self.feed_loading = true;
        cx.notify();
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_weekly_series_list() })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(list) => {
                    let first_num = list.first().map(|s| s.number).unwrap_or(0);
                    app.weekly_series = list;
                    if first_num > 0 {
                        app.load_weekly_issue(first_num, cx);
                    } else {
                        app.feed_loading = false;
                        cx.notify();
                    }
                }
                Err(e) => {
                    app.feed_loading = false;
                    app.feed_error = Some(e.into());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn load_weekly_issue(&mut self, number: u32, cx: &mut Context<Self>) {
        self.selected_weekly_num = number;
        self.feed_loading = true;
        self.feed_error = None;
        cx.notify();
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_weekly_series_videos(number) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.feed_loading = false;
                match res {
                    Ok(videos) => app.apply_feed_videos(videos, cx),
                    Err(e) => app.feed_error = Some(e.into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn load_ai_summary_for_current(&mut self, cx: &mut Context<Self>) {
        let Some(detail) = self.video_detail.as_ref() else {
            self.ai_summary_error = Some("请先打开一个 B 站视频".into());
            cx.notify();
            return;
        };
        let bvid = detail.bvid.clone();
        let cid = self
            .episodes
            .get(self.current_episode)
            .map(|e| e.cid)
            .filter(|&c| c > 0)
            .unwrap_or(detail.cid);
        let up_mid = detail.up_mid;
        self.ai_summary_loading = true;
        self.ai_summary_error = None;
        cx.notify();

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_ai_summary(&bvid, cid, up_mid) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.ai_summary_loading = false;
                match res {
                    Ok(sum) => {
                        app.ai_summary = Some(sum);
                        app.ai_summary_error = None;
                    }
                    Err(e) => {
                        app.ai_summary = None;
                        app.ai_summary_error = Some(e.into());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn add_video_note_current(&mut self, cx: &mut Context<Self>) {
        let text = format!("{}{}", self.note_draft, self.note_marked_text)
            .trim()
            .to_string();
        if text.is_empty() {
            return;
        }
        let bvid = self.current_bvid.clone().unwrap_or_else(|| "local".into());
        let ts = self.effective_pos_dur().0;
        self.video_notes.push(VideoNote {
            bvid,
            timestamp_sec: ts,
            content: text,
        });
        save_notes_to_disk(&self.video_notes);
        self.note_draft.clear();
        self.note_marked_text.clear();
        self.show_toast(format!("已保存时间戳笔记 @ {}", format_time(ts)), cx);
    }

    pub fn delete_video_note(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.video_notes.len() {
            self.video_notes.remove(idx);
            save_notes_to_disk(&self.video_notes);
            cx.notify();
        }
    }

    pub fn load_official_subtitle_tracks(&mut self, cx: &mut Context<Self>) {
        let Some(detail) = self.video_detail.as_ref() else {
            return;
        };
        let bvid = detail.bvid.clone();
        let cid = self
            .episodes
            .get(self.current_episode)
            .map(|e| e.cid)
            .filter(|&c| c > 0)
            .unwrap_or(detail.cid);
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_subtitle_tracks(&bvid, cid) })
                .await;
            let _ = this.update(cx, |app, cx| {
                match res {
                    Ok(tracks) => {
                        let n = tracks.len();
                        app.subtitle_tracks = tracks;
                        if n > 0 {
                            app.show_toast(format!("检测到 {n} 条官方 CC/AI 字幕"), cx);
                        } else {
                            app.show_toast("当前视频暂无官方字幕轨道", cx);
                        }
                    }
                    Err(e) => app.show_toast(format!("读取字幕轨失败：{e}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn apply_official_subtitle(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(sub) = self.subtitle_tracks.get(idx).cloned() else {
            return;
        };
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let bcc = bili.download_bcc_json(&sub.subtitle_url)?;
                    let srt = pili_bili::bcc_json_to_srt(&bcc)?;
                    let path = storage_dir().join(format!("cc_sub_{}.srt", sub.id));
                    std::fs::write(&path, srt).map_err(|e| e.to_string())?;
                    Ok::<_, String>((sub.lan_doc, path))
                })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok((name, path)) => {
                    app.mpv.add_subtitle(path.to_string_lossy().into_owned());
                    app.show_toast(format!("已挂载字幕：{name}"), cx);
                }
                Err(e) => app.show_toast(e, cx),
            });
        })
        .detach();
    }

    pub fn export_official_subtitle(&mut self, idx: usize, as_vtt: bool, cx: &mut Context<Self>) {
        let Some(sub) = self.subtitle_tracks.get(idx).cloned() else {
            return;
        };
        let ext = if as_vtt { "vtt" } else { "srt" };
        let bili = Arc::clone(&self.bili);
        let save_path = rfd::FileDialog::new()
            .set_file_name(format!("subtitle_{}.{}", sub.lan, ext))
            .add_filter("Subtitle", &[ext])
            .save_file();
        let Some(dest) = save_path else {
            return;
        };
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let bcc = bili.download_bcc_json(&sub.subtitle_url)?;
                    let text = if as_vtt {
                        pili_bili::bcc_json_to_vtt(&bcc)?
                    } else {
                        pili_bili::bcc_json_to_srt(&bcc)?
                    };
                    std::fs::write(&dest, text).map_err(|e| e.to_string())?;
                    Ok::<_, String>(dest)
                })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(p) => app.show_toast(format!("字幕已导出：{}", p.display()), cx),
                Err(e) => app.show_toast(e, cx),
            });
        })
        .detach();
    }

    pub fn open_external_subtitle_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(file) = rfd::FileDialog::new()
            .add_filter("字幕文件", &["srt", "vtt", "ass", "ssa", "json"])
            .pick_file()
        else {
            return;
        };
        let path_str = if file
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("json"))
            .unwrap_or(false)
        {
            match std::fs::read_to_string(&file).and_then(|j| {
                pili_bili::bcc_json_to_srt(&j)
                    .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
            }) {
                Ok(srt) => {
                    let out = storage_dir().join("imported_bcc.srt");
                    let _ = std::fs::write(&out, srt);
                    out.to_string_lossy().into_owned()
                }
                Err(e) => {
                    self.show_toast(format!("解析 BCC JSON 失败：{e}"), cx);
                    return;
                }
            }
        } else {
            file.to_string_lossy().into_owned()
        };
        self.mpv.add_subtitle(path_str);
        self.show_toast(
            format!(
                "已加载外挂字幕：{}",
                file.file_name().and_then(|n| n.to_str()).unwrap_or("")
            ),
            cx,
        );
    }

    pub fn adjust_sub_delay(&mut self, delta: f64, cx: &mut Context<Self>) {
        let next = ((self.mpv_snap.sub_delay_sec + delta) * 10.0).round() / 10.0;
        self.mpv.set_sub_delay(next);
        self.mpv_snap.sub_delay_sec = next;
        self.show_osd(format!("字幕偏移 {next:+.1}s"), None, cx);
    }

    pub fn refresh_msg_unread(&mut self, cx: &mut Context<Self>) {
        if !self.user.is_login {
            return;
        }
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_msg_unread() })
                .await;
            let _ = this.update(cx, |app, cx| {
                if let Ok(u) = res {
                    app.unread_msg_count = u.total();
                    app.msg_unread = u;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn set_messages_tab(&mut self, tab: &'static str, cx: &mut Context<Self>) {
        self.messages_tab = tab;
        self.load_messages(tab, cx);
    }

    pub fn load_messages(&mut self, tab: &'static str, cx: &mut Context<Self>) {
        self.messages_loading = true;
        self.messages_error = None;
        cx.notify();
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_messages(tab) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.messages_loading = false;
                match res {
                    Ok(items) => app.messages_items = items,
                    Err(e) => {
                        app.messages_items.clear();
                        app.messages_error = Some(e.into());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn add_blocked_tag(&mut self, tag: String, cx: &mut Context<Self>) {
        let trimmed = tag.trim().to_string();
        if trimmed.is_empty() || self.blocked_tags.iter().any(|t| t == &trimmed) {
            return;
        }
        self.blocked_tags.push(trimmed.clone());
        self.save_settings();
        self.show_toast(format!("已添加屏蔽词/标签：{trimmed}"), cx);
    }

    pub fn remove_blocked_tag(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.blocked_tags.len() {
            self.blocked_tags.remove(idx);
            self.save_settings();
            cx.notify();
        }
    }

    pub fn record_filter_hit(&mut self, kind: &str, target: &str, reason: &str) {
        self.filter_logs.insert(
            0,
            FilterHitLog {
                kind: kind.to_string(),
                target: target.to_string(),
                reason: reason.to_string(),
            },
        );
        self.filter_logs.truncate(100);
        save_filter_logs_to_disk(&self.filter_logs);
    }

    pub fn clear_filter_logs(&mut self, cx: &mut Context<Self>) {
        self.filter_logs.clear();
        save_filter_logs_to_disk(&self.filter_logs);
        self.show_toast("已清空过滤命中日志", cx);
    }

    pub fn set_download_limit_kbps(&mut self, kbps: u64, cx: &mut Context<Self>) {
        self.download_limit_kbps = kbps;
        pili_core::set_download_limit_kbps_native(kbps);
        self.save_settings();
        let label = if kbps == 0 {
            "不限速".to_string()
        } else {
            format!("{:.1} MB/s", kbps as f64 / 1024.0)
        };
        self.show_toast(format!("下载限速已设为：{label}"), cx);
    }

    pub fn open_offline_split_track_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(video_path) = rfd::FileDialog::new()
            .set_title("选择离线视频轨文件 (.m4s / .mp4 / .mkv)")
            .add_filter("视频轨", &["m4s", "mp4", "mkv", "flv"])
            .pick_file()
        else {
            return;
        };
        let audio_path = rfd::FileDialog::new()
            .set_title("选择对应音频轨文件（可取消）")
            .add_filter("音频轨", &["m4s", "m4a", "aac", "mp3", "opus"])
            .pick_file();
        let uri = pili_mpv::build_edl_uri(
            &video_path.to_string_lossy(),
            audio_path.as_ref().map(|p| p.to_str().unwrap_or("")),
        );
        let title = video_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("离线视频")
            .to_string();
        self.mpv.set_audio_only(false);
        self.mpv_snap.audio_only = false;
        self.mpv.open(uri, Some(title.clone()));
        self.navigate(Route::Player, cx);
        self.show_toast(format!("已启动离线分轨播放：{title}"), cx);
    }

    pub fn export_local_zip_backup(&mut self, cx: &mut Context<Self>) {
        let Some(dest) = rfd::FileDialog::new()
            .set_file_name("bilipaw-backup.zip")
            .add_filter("ZIP 备份", &["zip"])
            .save_file()
        else {
            return;
        };
        self.save_settings();
        match export_zip_backup(&dest) {
            Ok(n) => self.show_toast(format!("已导出 {n} 个配置到 {}", dest.display()), cx),
            Err(e) => self.show_toast(e, cx),
        }
    }

    pub fn import_local_zip_backup(&mut self, cx: &mut Context<Self>) {
        let Some(src) = rfd::FileDialog::new()
            .add_filter("ZIP 备份", &["zip"])
            .pick_file()
        else {
            return;
        };
        match import_zip_backup(&src) {
            Ok(n) => {
                self.video_notes = load_notes_from_disk();
                self.filter_logs = load_filter_logs_from_disk();
                self.show_toast(format!("已导入 {n} 个配置文件（重启后主题/参数完全生效）"), cx);
            }
            Err(e) => self.show_toast(e, cx),
        }
    }

    pub fn run_webdav_upload(&mut self, cx: &mut Context<Self>) {
        self.save_settings();
        let bili = Arc::clone(&self.bili);
        let url = self.webdav_url.clone();
        let user = self.webdav_user.clone();
        let pass = self.webdav_pass.clone();
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { webdav_upload(&bili, &url, &user, &pass) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(m) | Err(m) => app.show_toast(m, cx),
            });
        })
        .detach();
    }

    pub fn run_webdav_download(&mut self, cx: &mut Context<Self>) {
        let bili = Arc::clone(&self.bili);
        let url = self.webdav_url.clone();
        let user = self.webdav_user.clone();
        let pass = self.webdav_pass.clone();
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { webdav_download(&bili, &url, &user, &pass) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(m) => {
                    app.video_notes = load_notes_from_disk();
                    app.filter_logs = load_filter_logs_from_disk();
                    app.show_toast(m, cx);
                }
                Err(e) => app.show_toast(e, cx),
            });
        })
        .detach();
    }

    // ========================================================================
    // M5-D: Zero-Copy GPU HWND + Anime4K GLSL + GPU libass Danmaku + WinRT OCR
    // ========================================================================

    pub fn toggle_gpu_hwnd_mode(&mut self, cx: &mut Context<Self>) {
        let next = !self.enable_gpu_hwnd;
        self.enable_gpu_hwnd = next;
        self.anims.set_switch("sw-gpu-hwnd", next);
        if next {
            if let Some(child_hwnd) = win_native::ensure_video_child_hwnd() {
                self.mpv.restart_backend(Some(child_hwnd));
                let shaders = resolve_glsl_shaders(&self.anime4k_preset);
                self.mpv.set_glsl_shaders(shaders);
                self.show_toast("已切换为 D3D11 零拷贝 GPU 渲染模式（支持 Anime4K 超分）", cx);
            } else {
                self.enable_gpu_hwnd = false;
                self.anims.set_switch("sw-gpu-hwnd", false);
                self.show_toast("窗口尚未就绪，请稍后再试", cx);
            }
        } else {
            win_native::sync_video_child_hwnd(false, 0, 0, 0, 0);
            self.mpv.restart_backend(None);
            self.show_toast("已切回 GPUI 柔雾合成模式（零遮挡玻璃浮层）", cx);
        }
        self.save_settings();
        cx.notify();
    }

    pub fn set_anime4k_preset(&mut self, preset: &str, cx: &mut Context<Self>) {
        self.anime4k_preset = preset.to_string();
        let list = resolve_glsl_shaders(preset);
        self.mpv.set_glsl_shaders(list.clone());
        self.save_settings();
        let label = anime4k_preset_label(preset);
        if preset != "off" && !self.enable_gpu_hwnd {
            self.show_toast(format!("已记录超分预设「{label}」，开启 D3D11 GPU 零拷贝渲染后实时生效"), cx);
        } else if preset != "off" && list.is_empty() {
            self.show_toast("未找到 assets/anime4k/*.glsl 着色器文件", cx);
        } else {
            self.show_toast(format!("Anime4K 超分已切换为：{label}"), cx);
        }
    }

    pub fn sync_gpu_danmaku_ass(&mut self) {
        if !self.enable_gpu_hwnd || !self.enable_gpu_danmaku || !self.show_danmaku {
            return;
        }
        if self.danmaku_entries.is_empty() {
            return;
        }
        if let Ok(path) = write_danmaku_ass(
            &self.danmaku_entries,
            self.danmaku_prefs.opacity,
            self.danmaku_prefs.font_scale,
        ) {
            self.mpv.add_subtitle(path.to_string_lossy().into_owned());
        }
    }

    pub fn run_pause_frame_ocr(&mut self, cx: &mut Context<Self>) {
        if let Some((w, h, bgra)) = self.last_frame_bgra.clone() {
            self.show_toast("正在调用 Windows OCR 识别当前画面文字...", cx);
            cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
                let res = cx
                    .background_executor()
                    .spawn(async move { win_native::recognize_bgra_ocr(w, h, &bgra) })
                    .await;
                let _ = this.update(cx, |app, cx| match res {
                    Ok(txt) if !txt.trim().is_empty() => {
                        cx.write_to_clipboard(ClipboardItem::new_string(txt.clone()));
                        app.ocr_result_text = Some(txt.clone().into());
                        app.show_toast("OCR 识别完成，文字已复制到剪贴板！", cx);
                    }
                    Ok(_) => app.show_toast("当前画面未识别到文字", cx),
                    Err(e) => app.show_toast(format!("OCR 失败：{e}"), cx),
                });
            })
            .detach();
            return;
        }

        if self.enable_gpu_hwnd && self.mpv_snap.has_media {
            let tmp_png: PathBuf = storage_dir().join("ocr_capture_tmp.png");
            let tmp_s = tmp_png.to_string_lossy().into_owned();
            self.mpv.screenshot_to_file(tmp_s);
            self.show_toast("正在截取 GPU 帧并执行 OCR...", cx);
            cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(320))
                    .await;
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        let img = image::open(&tmp_png)
                            .map_err(|e| format!("读取截图失败：{e}"))?
                            .into_rgba8();
                        let (w, h) = img.dimensions();
                        let mut bgra = img.into_raw();
                        for px in bgra.chunks_exact_mut(4) {
                            px.swap(0, 2);
                        }
                        let _ = std::fs::remove_file(&tmp_png);
                        win_native::recognize_bgra_ocr(w, h, &bgra)
                    })
                    .await;
                let _ = this.update(cx, |app, cx| match res {
                    Ok(txt) if !txt.trim().is_empty() => {
                        cx.write_to_clipboard(ClipboardItem::new_string(txt.clone()));
                        app.ocr_result_text = Some(txt.into());
                        app.show_toast("GPU 帧 OCR 完成，文字已复制到剪贴板！", cx);
                    }
                    Ok(_) => app.show_toast("未识别到画面文字", cx),
                    Err(e) => app.show_toast(format!("OCR 失败：{e}"), cx),
                });
            })
            .detach();
            return;
        }

        self.show_toast("请先播放视频后再使用画面 OCR 识字", cx);
    }
}
