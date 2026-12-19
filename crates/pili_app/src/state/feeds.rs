use std::collections::HashSet;
use std::sync::Arc;

use gpui::*;
use pili_bili::{extract_bvid, DynamicUpItem, FeedVideo, LiveRoomItem};

use super::{feed_video_to_card, FeedSource, InputTarget, PiliApp, Route};

impl PiliApp {
    // ========================================================================
    // Live Bilibili Feeds: Recommend / Popular / Dynamic / Bangumi / Search
    // ========================================================================

    pub fn load_home_feed(&mut self, increment_fresh: bool, cx: &mut Context<Self>) {
        if increment_fresh {
            self.fresh_idx = self.fresh_idx.wrapping_add(1).max(1);
        }
        self.feed_source = FeedSource::Recommend;
        self.feed_loading = true;
        self.feed_error = None;
        cx.notify();

        let bili = Arc::clone(&self.bili);
        let idx = self.fresh_idx;
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_home_feed(idx) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.feed_loading = false;
                match res {
                    Ok(videos) if !videos.is_empty() => app.apply_feed_videos(videos, cx),
                    Ok(_) => {
                        app.feed_error = Some("推荐列表为空，请点击「换一批」重试".into());
                        cx.notify();
                    }
                    Err(e) => {
                        app.feed_error = Some(format!("拉取推荐流失败：{e}").into());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn load_popular_feed(&mut self, next_page: bool, cx: &mut Context<Self>) {
        if next_page {
            self.popular_page = self.popular_page.wrapping_add(1).max(1);
        } else {
            self.popular_page = 1;
        }
        self.feed_source = FeedSource::Popular;
        self.feed_loading = true;
        self.feed_error = None;
        cx.notify();

        let bili = Arc::clone(&self.bili);
        let page = self.popular_page;
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_popular(page) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.feed_loading = false;
                match res {
                    Ok(videos) if !videos.is_empty() => app.apply_feed_videos(videos, cx),
                    Ok(_) => {
                        app.feed_error = Some("热门榜单为空".into());
                        cx.notify();
                    }
                    Err(e) => {
                        app.feed_error = Some(format!("获取综合热门失败：{e}").into());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn load_dynamic_feed(&mut self, refresh_portal: bool, cx: &mut Context<Self>) {
        self.dynamic_generation = self.dynamic_generation.wrapping_add(1);
        let gen = self.dynamic_generation;
        let selected_mid = self.dynamic_selected_mid;

        self.dynamic_loading = true;
        self.dynamic_loading_more = false;
        self.dynamic_error = None;
        self.dynamic_offset = None;
        cx.notify();

        // 1. Fetch followed UP portal list + currently live UPs in parallel when needed
        if refresh_portal || self.dynamic_ups.is_empty() {
            let bili_portal = Arc::clone(&self.bili);
            cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
                let res = cx
                    .background_executor()
                    .spawn(async move { bili_portal.fetch_dynamic_portal() })
                    .await;
                if let Ok(ups) = res {
                    let _ = this.update(cx, |app, cx| {
                        let avatar_urls: Vec<String> = ups
                            .iter()
                            .take(40)
                            .map(|u| u.face.clone())
                            .filter(|u| !u.is_empty())
                            .collect();
                        app.dynamic_ups = ups;
                        for u in avatar_urls {
                            app.ensure_image_loaded(&u, Some("@128w_128h_1c.webp"), cx);
                        }
                        cx.notify();
                    });
                }
            })
            .detach();
        }

        // 2. Fetch dynamic video feed (all or filtered by selected UP mid)
        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_dynamic_videos(selected_mid, None) })
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.dynamic_generation != gen {
                    return;
                }
                app.dynamic_loading = false;
                match res {
                    Ok((videos, next_offset)) => {
                        app.dynamic_offset = next_offset;
                        let urls: Vec<String> =
                            videos.iter().map(|v| v.cover_url.clone()).collect();
                        app.dynamic_cards = videos
                            .into_iter()
                            .enumerate()
                            .map(|(idx, v)| feed_video_to_card(idx, v))
                            .collect();
                        for u in urls {
                            app.ensure_image_loaded(&u, Some("@672w_420h_1c.webp"), cx);
                        }
                        if app.dynamic_cards.is_empty() {
                            app.dynamic_error = Some(if selected_mid.is_some() {
                                "该 UP 主近期暂无视频投稿动态".into()
                            } else {
                                "关注动态暂无最新视频投稿".into()
                            });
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

    pub fn select_dynamic_up(&mut self, mid: Option<u64>, cx: &mut Context<Self>) {
        if self.dynamic_selected_mid == mid
            && (!self.dynamic_cards.is_empty() || !self.dynamic_rich_items.is_empty())
        {
            return;
        }
        self.dynamic_selected_mid = mid;
        if let Some(target_mid) = mid {
            if let Some(up) = self.dynamic_ups.iter_mut().find(|u| u.mid == target_mid) {
                up.has_update = false;
            }
        }
        if self.dynamic_tab == pili_bili::DynamicTab::Video {
            self.load_dynamic_feed(false, cx);
        } else {
            self.load_dynamic_rich(false, cx);
        }
    }

    pub fn load_more_dynamic(&mut self, cx: &mut Context<Self>) {
        if self.dynamic_loading || self.dynamic_loading_more {
            return;
        }
        let Some(offset) = self.dynamic_offset.clone() else {
            return;
        };
        let gen = self.dynamic_generation;
        let selected_mid = self.dynamic_selected_mid;
        self.dynamic_loading_more = true;
        cx.notify();

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_dynamic_videos(selected_mid, Some(&offset)) })
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.dynamic_generation != gen {
                    return;
                }
                app.dynamic_loading_more = false;
                match res {
                    Ok((videos, next_offset)) => {
                        app.dynamic_offset = next_offset;
                        let existing: HashSet<String> = app
                            .dynamic_cards
                            .iter()
                            .map(|c| c.bvid.clone())
                            .collect();
                        let start_idx = app.dynamic_cards.len();
                        let mut new_urls = Vec::new();
                        let mut added = 0usize;
                        for v in videos {
                            if existing.contains(&v.bvid) {
                                continue;
                            }
                            new_urls.push(v.cover_url.clone());
                            app.dynamic_cards
                                .push(feed_video_to_card(start_idx + added, v));
                            added += 1;
                        }
                        for u in new_urls {
                            app.ensure_image_loaded(&u, Some("@672w_420h_1c.webp"), cx);
                        }
                        if added == 0 {
                            app.show_toast("已加载全部近期动态视频", cx);
                        } else {
                            cx.notify();
                        }
                    }
                    Err(e) => {
                        app.show_toast(format!("加载更多动态失败：{e}"), cx);
                    }
                }
            });
        })
        .detach();
    }

    pub fn open_dynamic_live_up(&mut self, up: DynamicUpItem, cx: &mut Context<Self>) {
        if up.live_room_id <= 0 {
            self.select_dynamic_up(Some(up.mid), cx);
            return;
        }
        self.anims.nav_pill_idx.set_target(4.0);
        let room = LiveRoomItem {
            room_id: up.live_room_id,
            uid: up.mid,
            title: if up.live_title.is_empty() {
                format!("{} 的直播间", up.uname)
            } else {
                up.live_title
            },
            uname: up.uname,
            face: up.face,
            cover: String::new(),
            area_name: "关注开播".into(),
            online: 0,
        };
        self.open_live_room(room, cx);
    }

    pub fn load_bangumi_ranking(&mut self, cx: &mut Context<Self>) {
        self.bangumi_loading = true;
        self.feed_error = None;
        cx.notify();

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_bangumi_ranking() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.bangumi_loading = false;
                match res {
                    Ok(items) => {
                        let urls: Vec<String> = items.iter().map(|i| i.cover.clone()).collect();
                        app.bangumi_items = items;
                        for u in urls {
                            app.ensure_image_loaded(&u, Some("@420w_560h_1c.webp"), cx);
                        }
                        cx.notify();
                    }
                    Err(e) => {
                        app.feed_error = Some(format!("获取番剧榜失败：{e}").into());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn submit_search(&mut self, raw: String, cx: &mut Context<Self>) {
        let query = raw.trim().to_string();
        if query.is_empty() {
            return;
        }
        self.show_command_palette = false;
        self.anims.palette_modal.set_target(0.0);
        self.input_target = InputTarget::None;
        self.search_marked_text.clear();

        if let Some(bvid) = extract_bvid(&query) {
            self.show_toast(format!("识别到 {}，正在空降 4K 剧场...", bvid), cx);
            self.open_bili_video_fast(bvid, 0, cx);
            return;
        }

        // Stop playback cleanly if leaving Player/Live to view search results on Home
        self.stop_media_on_route_exit(Route::Home);
        self.route = Route::Home;
        self.anims.nav_pill_idx.set_target(0.0);
        self.anims.page_enter.trigger_from(0.0, 1.0);
        self.selected_category = "全部";
        self.feed_source = FeedSource::Search(query.clone());
        self.feed_loading = true;
        self.feed_error = None;
        self.show_toast(format!("正在搜索「{}」...", query), cx);

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let q = query.clone();
            let res = cx
                .background_executor()
                .spawn(async move { bili.search_videos(&q) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.feed_loading = false;
                match res {
                    Ok(videos) if !videos.is_empty() => {
                        let count = videos.len();
                        app.apply_feed_videos(videos, cx);
                        app.show_toast(format!("找到 {} 条与「{}」相关的视频", count, query), cx);
                    }
                    Ok(_) => {
                        app.feed_error = Some(format!("未找到与「{}」相关的视频", query).into());
                        cx.notify();
                    }
                    Err(e) => {
                        app.feed_error = Some(format!("搜索失败：{e}").into());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub(super) fn apply_feed_videos(&mut self, videos: Vec<FeedVideo>, cx: &mut Context<Self>) {
        let mut filtered = Vec::with_capacity(videos.len());
        let mut hits: Vec<(&'static str, String, String)> = Vec::new();
        for v in videos {
            if self.blocked_ups.iter().any(|b| b == &v.up_name) {
                hits.push(("UP屏蔽", v.title.clone(), format!("UP：{}", v.up_name)));
                continue;
            }
            if let Some(tag) = self
                .blocked_tags
                .iter()
                .find(|kw| !kw.is_empty() && v.title.contains(kw.as_str()))
            {
                hits.push(("关键词屏蔽", v.title.clone(), format!("命中：{tag}")));
                continue;
            }
            filtered.push(v);
        }
        for (kind, target, reason) in hits {
            self.record_filter_hit(kind, &target, &reason);
        }
        let urls: Vec<String> = filtered.iter().map(|v| v.cover_url.clone()).collect();
        self.cards = filtered
            .into_iter()
            .enumerate()
            .map(|(idx, v)| feed_video_to_card(idx, v))
            .collect();
        for u in urls {
            self.ensure_image_loaded(&u, Some("@672w_420h_1c.webp"), cx);
        }
        cx.notify();
    }

}
