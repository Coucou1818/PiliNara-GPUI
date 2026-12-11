use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use gpui::*;
use pili_bili::{LiveRoomItem, BILI_REFERER, BILI_USER_AGENT};
use pili_core::live_danmaku::LiveConfig;
use serde_json::Value;

use super::{sanitize_filename, scan_exported_mp4s, DownloadJob, DownloadPhase, LiveChatMsg, LiveEngineStats, PiliApp, Route};

impl PiliApp {
    // ========================================================================
    // M3 Live Rooms + Real Live Playback + pili_core High-Concurrency WS Danmaku
    // ========================================================================

    pub fn load_live_rooms(&mut self, next_page: bool, cx: &mut Context<Self>) {
        if next_page {
            self.live_page = self.live_page.wrapping_add(1).max(1);
        } else {
            self.live_page = 1;
        }
        self.live_loading = true;
        self.live_error = None;
        cx.notify();

        let bili = Arc::clone(&self.bili);
        let page = self.live_page;
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_live_rooms(page) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.live_loading = false;
                match res {
                    Ok(rooms) => {
                        let urls: Vec<String> = rooms.iter().map(|r| r.cover.clone()).collect();
                        app.live_rooms = rooms;
                        for u in urls {
                            app.ensure_image_loaded(&u, Some("@640w_360h_1c.webp"), cx);
                        }
                        cx.notify();
                    }
                    Err(e) => {
                        app.live_error = Some(format!("加载直播广场失败：{e}").into());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn open_live_room(&mut self, room: LiveRoomItem, cx: &mut Context<Self>) {
        self.close_active_live(false);
        self.route = Route::Live;
        self.anims.page_enter.trigger_from(0.0, 1.0);
        self.live_loading = true;
        self.live_error = None;
        self.live_messages.clear();
        self.live_engine_stats = LiveEngineStats::default();
        self.show_toast(format!("正在连接「{}」直播间与 Rust 弹幕引擎...", room.uname), cx);

        let room_id = room.room_id;
        let bili = Arc::clone(&self.bili);
        let uid = self.user.mid as i64;
        let enable_dm = self.rust_core.enable_live_danmaku;

        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let bili_play = Arc::clone(&bili);
            let play_res = cx
                .background_executor()
                .spawn(async move { bili_play.fetch_live_play_info(room_id) })
                .await;

            match play_res {
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.live_loading = false;
                        app.live_error = Some(format!("进入直播间失败：{e}").into());
                        app.show_toast(format!("进入直播间失败：{e}"), cx);
                    });
                }
                Ok(info) => {
                    let real_room_id = info.room_id;
                    let first_url = info.stream_urls.first().cloned();
                    let title = info.title.clone();
                    let face = info.face.clone();

                    let _ = this.update(cx, |app, cx| {
                        app.live_loading = false;
                        app.active_live_stream_idx = 0;
                        app.active_live = Some(info);
                        app.ensure_image_loaded(&face, Some("@128w_128h_1c.webp"), cx);
                        if let Some(url) = first_url {
                            app.mpv.open_stream(url, Some(title), 0.0, None);
                        } else {
                            app.show_toast("该直播间当前未开播或无可用流", cx);
                        }
                        cx.notify();
                    });

                    if enable_dm {
                        let bili_dm = Arc::clone(&bili);
                        let buvid = bili_dm.buvid3();
                        let auth_res = cx
                            .background_executor()
                            .spawn(async move { bili_dm.fetch_live_danmu_auth(real_room_id) })
                            .await;
                        if let Ok(auth) = auth_res {
                            let sid = pili_core::connect_live_native(LiveConfig {
                                servers: auth.servers,
                                room_id: real_room_id,
                                uid,
                                token: auth.token,
                                buvid,
                                allow_cmds: vec![
                                    "DANMU_MSG".into(),
                                    "SEND_GIFT".into(),
                                    "WATCHED_CHANGE".into(),
                                    "SUPER_CHAT_MESSAGE".into(),
                                ],
                            });
                            let _ = this.update(cx, |app, cx| {
                                if app
                                    .active_live
                                    .as_ref()
                                    .map(|l| l.room_id == real_room_id)
                                    .unwrap_or(false)
                                {
                                    app.live_session_id = sid;
                                    cx.notify();
                                } else if sid > 0 {
                                    pili_core::close_live_native(sid);
                                }
                            });
                        }
                    }
                }
            }
        })
        .detach();
    }

    pub fn switch_live_stream(&mut self, cx: &mut Context<Self>) {
        let Some(live) = self.active_live.as_ref() else {
            return;
        };
        if live.stream_urls.len() <= 1 {
            return;
        }
        self.active_live_stream_idx = (self.active_live_stream_idx + 1) % live.stream_urls.len();
        let url = live.stream_urls[self.active_live_stream_idx].clone();
        let title = live.title.clone();
        self.mpv.open_stream(url, Some(title), 0.0, None);
        self.show_toast(
            format!(
                "已切换直播线路 {}/{}",
                self.active_live_stream_idx + 1,
                live.stream_urls.len()
            ),
            cx,
        );
    }

    pub fn close_active_live(&mut self, stop_mpv: bool) {
        if self.live_session_id > 0 {
            pili_core::close_live_native(self.live_session_id);
            self.live_session_id = 0;
        }
        self.active_live = None;
        self.live_messages.clear();
        self.live_engine_stats = LiveEngineStats::default();
        if stop_mpv {
            self.mpv.stop();
            if let Some(old) = self.video_frame_img.take() {
                self.pending_drop_frames.push(old);
            }
        }
    }

    pub(super) fn poll_live_danmaku(&mut self) -> bool {
        if self.live_session_id == 0 {
            return false;
        }
        let Some(json_str) = pili_core::poll_live_json_native(self.live_session_id, 60) else {
            return false;
        };
        let Ok(v) = serde_json::from_str::<Value>(&json_str) else {
            return false;
        };
        let mut changed = false;
        let connected = v["connected"].as_bool().unwrap_or(false);
        let reconnects = v["reconnects"].as_u64().unwrap_or(0) as u32;
        let kept = v["kept"].as_u64().unwrap_or(0);
        let dropped = v["dropped"].as_u64().unwrap_or(0);
        if connected != self.live_engine_stats.connected || kept != self.live_engine_stats.kept {
            changed = true;
        }
        self.live_engine_stats = LiveEngineStats {
            connected,
            reconnects,
            kept,
            dropped,
        };

        if let Some(msgs) = v["messages"].as_array() {
            for m in msgs {
                let cmd = m["cmd"].as_str().unwrap_or("");
                if cmd.starts_with("DANMU_MSG") {
                    let text = m["info"][1].as_str().unwrap_or("").trim();
                    let uname = m["info"][2][1].as_str().unwrap_or("观众");
                    let color = m["info"][0][3].as_u64().unwrap_or(0xFFFFFF) as u32;
                    if !text.is_empty() {
                        let track = self.live_msg_seq % 8;
                        self.live_msg_seq = self.live_msg_seq.wrapping_add(1);
                        self.live_messages.push_back(LiveChatMsg {
                            uname: uname.to_string().into(),
                            text: text.to_string().into(),
                            is_gift: false,
                            color_rgb: if color == 0 { 0xFFFFFF } else { color },
                            arrived_at: Instant::now(),
                            track,
                        });
                        while self.live_messages.len() > 160 {
                            self.live_messages.pop_front();
                        }
                        changed = true;
                    }
                } else if cmd == "SEND_GIFT" {
                    let uname = m["data"]["uname"].as_str().unwrap_or("观众");
                    let gift = m["data"]["giftName"].as_str().unwrap_or("礼物");
                    let num = m["data"]["num"].as_u64().unwrap_or(1);
                    let track = self.live_msg_seq % 8;
                    self.live_msg_seq = self.live_msg_seq.wrapping_add(1);
                    self.live_messages.push_back(LiveChatMsg {
                        uname: uname.to_string().into(),
                        text: format!("投喂了 {gift} ×{num}").into(),
                        is_gift: true,
                        color_rgb: 0xFF7AC6,
                        arrived_at: Instant::now(),
                        track,
                    });
                    while self.live_messages.len() > 160 {
                        self.live_messages.pop_front();
                    }
                    changed = true;
                } else if cmd == "SUPER_CHAT_MESSAGE" {
                    let uname = m["data"]["user_info"]["uname"].as_str().unwrap_or("SC");
                    let text = m["data"]["message"].as_str().unwrap_or("");
                    let price = m["data"]["price"].as_u64().unwrap_or(0);
                    if !text.is_empty() {
                        let track = self.live_msg_seq % 8;
                        self.live_msg_seq = self.live_msg_seq.wrapping_add(1);
                        self.live_messages.push_back(LiveChatMsg {
                            uname: format!("SC ¥{price} · {uname}").into(),
                            text: text.to_string().into(),
                            is_gift: true,
                            color_rgb: 0xFBBF24,
                            arrived_at: Instant::now(),
                            track,
                        });
                        changed = true;
                    }
                } else if cmd == "WATCHED_CHANGE" {
                    if let Some(num) = m["data"]["num"].as_u64() {
                        if let Some(live) = self.active_live.as_mut() {
                            live.online = num;
                            changed = true;
                        }
                    }
                }
            }
        }
        changed
    }

    // ========================================================================
    // M3 Multi-Thread Downloader + Pure-Rust Lossless MP4 Export Center
    // ========================================================================

    pub fn start_current_video_download(&mut self, cx: &mut Context<Self>) {
        let (Some(detail), Some(play_data)) = (self.video_detail.as_ref(), self.play_data.as_ref())
        else {
            self.show_toast("请先打开一个 B 站视频再点击离线缓存", cx);
            return;
        };
        let Some(video_stream) = play_data.videos.get(self.selected_stream_idx) else {
            self.show_toast("当前视频无可用 DASH 视频流", cx);
            return;
        };

        let _ = std::fs::create_dir_all(&self.download_dir);
        let safe_title = sanitize_filename(&detail.title);
        let safe_q = sanitize_filename(&video_stream.label);
        let base_name = format!("{}_{}_{}", safe_title, detail.bvid, safe_q);
        let output_mp4 = self.download_dir.join(format!("{base_name}.mp4"));
        let video_tmp = self.download_dir.join(format!(".{base_name}.video.m4s"));
        let audio_stream = play_data.audios.first();
        let audio_tmp = audio_stream.map(|_| self.download_dir.join(format!(".{base_name}.audio.m4s")));

        let mut headers = vec![
            ("Referer".to_string(), BILI_REFERER.to_string()),
            ("User-Agent".to_string(), BILI_USER_AGENT.to_string()),
        ];
        let cookie = self.bili.cookie_header();
        if !cookie.is_empty() {
            headers.push(("Cookie".to_string(), cookie));
        }

        let concurrency = self.rust_core.concurrency.clamp(2, 8) as usize;
        let video_task_id = pili_core::start_download_native(
            video_stream.urls.clone(),
            headers.clone(),
            video_tmp.to_string_lossy().into_owned(),
            concurrency,
        );
        let audio_task_id = match (audio_stream, &audio_tmp) {
            (Some(a), Some(path)) => pili_core::start_download_native(
                a.urls.clone(),
                headers,
                path.to_string_lossy().into_owned(),
                2,
            ),
            _ => 0,
        };

        let job_id = self.next_download_id;
        self.next_download_id += 1;

        self.download_jobs.insert(
            0,
            DownloadJob {
                id: job_id,
                bvid: detail.bvid.clone(),
                title: detail.title.clone().into(),
                quality_label: video_stream.label.clone().into(),
                cover_url: detail.cover_url.clone(),
                video_task_id,
                audio_task_id,
                video_tmp,
                audio_tmp,
                output_mp4,
                phase: DownloadPhase::Downloading,
                video_done: false,
                audio_done: audio_task_id == 0,
                video_downloaded: 0,
                video_total: 0,
                audio_downloaded: 0,
                audio_total: 0,
                speed_bps: 0,
            },
        );
        self.show_toast(
            format!(
                "已加入 Rust {} 线程下载队列（完成后自动无损封装 MP4）",
                concurrency
            ),
            cx,
        );
    }

    pub fn cancel_download_job(&mut self, job_id: u64, cx: &mut Context<Self>) {
        if let Some(job) = self.download_jobs.iter_mut().find(|j| j.id == job_id) {
            if job.video_task_id > 0 {
                pili_core::cancel_download_native(job.video_task_id, true);
            }
            if job.audio_task_id > 0 {
                pili_core::cancel_download_native(job.audio_task_id, true);
            }
            job.phase = DownloadPhase::Cancelled;
            self.show_toast("已取消下载任务并清理临时分片", cx);
        }
    }

    pub fn refresh_local_exports(&mut self) {
        self.local_exports = scan_exported_mp4s(&self.download_dir);
    }

    pub fn open_folder_in_explorer(&self, path: &Path, select_file: bool) {
        let mut cmd = std::process::Command::new("explorer");
        if select_file {
            cmd.arg(format!("/select,{}", path.display()));
        } else {
            let _ = std::fs::create_dir_all(path);
            cmd.arg(path);
        }
        let _ = cmd.spawn();
    }

    pub fn play_local_path(&mut self, path: &Path, cx: &mut Context<Self>) {
        let title = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "本地 MP4".into());
        self.close_active_live(false);
        self.mpv
            .open(path.to_string_lossy().into_owned(), Some(title.clone()));
        self.current_bvid = None;
        self.video_detail = None;
        self.play_data = None;
        self.player_loading = false;
        self.player_status = format!("本地无损 MP4 播放：{}", title).into();
        self.navigate(Route::Player, cx);
        self.show_toast(format!("正在播放本地 MP4：{}", title), cx);
    }

    pub(super) fn poll_downloads(&mut self, cx: &mut Context<Self>) -> bool {
        let mut dirty = false;
        let mut ready_to_mux: Vec<(u64, PathBuf, Option<PathBuf>, PathBuf)> = Vec::new();

        for job in &mut self.download_jobs {
            if !matches!(job.phase, DownloadPhase::Downloading) {
                continue;
            }
            let mut total_speed = 0u64;
            if !job.video_done && job.video_task_id > 0 {
                if let Some(p) = pili_core::poll_download_native(job.video_task_id) {
                    job.video_downloaded = p.downloaded;
                    job.video_total = p.total;
                    total_speed += p.speed_bps;
                    dirty = true;
                    match p.state.as_str() {
                        "done" => {
                            job.video_done = true;
                            pili_core::remove_download_native(job.video_task_id);
                        }
                        "failed" => {
                            job.phase = DownloadPhase::Failed(
                                p.error.unwrap_or_else(|| "视频流下载失败".into()),
                            );
                            continue;
                        }
                        "cancelled" => {
                            job.phase = DownloadPhase::Cancelled;
                            continue;
                        }
                        _ => {}
                    }
                }
            }
            if !job.audio_done && job.audio_task_id > 0 {
                if let Some(p) = pili_core::poll_download_native(job.audio_task_id) {
                    job.audio_downloaded = p.downloaded;
                    job.audio_total = p.total;
                    total_speed += p.speed_bps;
                    dirty = true;
                    match p.state.as_str() {
                        "done" => {
                            job.audio_done = true;
                            pili_core::remove_download_native(job.audio_task_id);
                        }
                        "failed" => {
                            job.phase = DownloadPhase::Failed(
                                p.error.unwrap_or_else(|| "音频流下载失败".into()),
                            );
                            continue;
                        }
                        "cancelled" => {
                            job.phase = DownloadPhase::Cancelled;
                            continue;
                        }
                        _ => {}
                    }
                }
            }
            job.speed_bps = total_speed;

            if job.video_done && job.audio_done {
                job.phase = DownloadPhase::Muxing;
                ready_to_mux.push((
                    job.id,
                    job.video_tmp.clone(),
                    job.audio_tmp.clone(),
                    job.output_mp4.clone(),
                ));
                dirty = true;
            }
        }

        for (job_id, v_tmp, a_tmp, out_mp4) in ready_to_mux {
            cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        let v_str = v_tmp.to_string_lossy().into_owned();
                        let a_str = a_tmp.as_ref().map(|p| p.to_string_lossy().into_owned());
                        let o_str = out_mp4.to_string_lossy().into_owned();
                        let mux = pili_core::mux_to_mp4_native(&v_str, a_str.as_deref(), &o_str);
                        if mux.ok {
                            let _ = std::fs::remove_file(&v_tmp);
                            if let Some(ap) = &a_tmp {
                                let _ = std::fs::remove_file(ap);
                            }
                        }
                        (mux, out_mp4)
                    })
                    .await;

                let _ = this.update(cx, |app, cx| {
                    let (mux, out_mp4) = res;
                    if let Some(job) = app.download_jobs.iter_mut().find(|j| j.id == job_id) {
                        if mux.ok {
                            job.phase = DownloadPhase::Done {
                                size_bytes: mux.bytes,
                                duration_ms: mux.duration_ms,
                            };
                            app.refresh_local_exports();
                            let name = out_mp4
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "video.mp4".into());
                            app.show_toast(
                                format!(
                                    "✓ 纯 Rust 无损 MP4 导出完成：{name}（{}ms）",
                                    mux.duration_ms
                                ),
                                cx,
                            );
                        } else {
                            job.phase = DownloadPhase::Failed(
                                mux.error.unwrap_or_else(|| "MP4 封装失败".into()),
                            );
                            app.show_toast("MP4 无损封装失败", cx);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }

        dirty
    }

}
