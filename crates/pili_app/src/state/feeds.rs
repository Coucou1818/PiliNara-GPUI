use std::sync::Arc;

use gpui::*;
use pili_bili::{extract_bvid, FeedVideo};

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

    pub fn load_dynamic_feed(&mut self, cx: &mut Context<Self>) {
        self.feed_source = FeedSource::Dynamic;
        self.feed_loading = true;
        self.feed_error = None;
        cx.notify();

        let bili = Arc::clone(&self.bili);
        cx.spawn(async move |this: WeakEntity<PiliApp>, cx: &mut AsyncApp| {
            let res = cx
                .background_executor()
                .spawn(async move { bili.fetch_dynamic_videos() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.feed_loading = false;
                match res {
                    Ok(videos) if !videos.is_empty() => app.apply_feed_videos(videos, cx),
                    Ok(_) => {
                        app.feed_error = Some("关注动态暂无最新视频投稿".into());
                        cx.notify();
                    }
                    Err(e) => {
                        app.feed_error = Some(e.into());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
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

    fn apply_feed_videos(&mut self, videos: Vec<FeedVideo>, cx: &mut Context<Self>) {
        let urls: Vec<String> = videos.iter().map(|v| v.cover_url.clone()).collect();
        self.cards = videos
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
