use serde_json::Value;

use crate::models::*;
use super::{
    codec_rank, collect_urls, normalize_https, parse_cn_count, parse_duration_str, BiliClient,
};

impl BiliClient {
    // ========================================================================
    // M4-1: BiliSponsorBlock (空降助手) & VideoShot (进度条缩略图雪碧图)
    // ========================================================================

    pub fn fetch_sponsor_segments(&self, bvid: &str) -> Vec<SponsorSegment> {
        if bvid.is_empty() {
            return Vec::new();
        }
        self.rt.block_on(async {
            let url = format!(
                "https://bsbsb.top/api/skipSegments?videoID={bvid}&categories=[\"sponsor\",\"selfpromo\",\"interaction\",\"intro\",\"outro\",\"preview\",\"music_offtopic\"]"
            );
            let resp = match self
                .http
                .get(&url)
                .timeout(std::time::Duration::from_secs(4))
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => r,
                _ => return Vec::new(),
            };
            let Ok(v) = resp.json::<Value>().await else {
                return Vec::new();
            };
            let mut out = Vec::new();
            if let Some(arr) = v.as_array() {
                for seg in arr {
                    let Some(pair) = seg["segment"].as_array() else {
                        continue;
                    };
                    if pair.len() < 2 {
                        continue;
                    }
                    let start = pair[0].as_f64().unwrap_or(0.0);
                    let end = pair[1].as_f64().unwrap_or(0.0);
                    if end <= start + 0.5 {
                        continue;
                    }
                    out.push(SponsorSegment {
                        uuid: seg["UUID"].as_str().unwrap_or("").to_string(),
                        start_sec: start,
                        end_sec: end,
                        category: seg["category"].as_str().unwrap_or("sponsor").to_string(),
                        action_type: seg["actionType"].as_str().unwrap_or("skip").to_string(),
                    });
                }
            }
            out.sort_by(|a, b| a.start_sec.total_cmp(&b.start_sec));
            out
        })
    }

    pub fn fetch_videoshot(&self, bvid: &str, cid: u64) -> Option<VideoShotData> {
        if bvid.is_empty() || cid == 0 {
            return None;
        }
        self.rt.block_on(async {
            let url = format!(
                "https://api.bilibili.com/x/player/videoshot?bvid={bvid}&cid={cid}&index=1"
            );
            let v = self.get_json(&url).await.ok()?;
            if v["code"].as_i64() != Some(0) {
                return None;
            }
            let d = &v["data"];
            let images: Vec<String> = d["image"]
                .as_array()?
                .iter()
                .filter_map(|x| x.as_str())
                .map(normalize_https)
                .filter(|s| !s.is_empty())
                .collect();
            if images.is_empty() {
                return None;
            }
            let index_sec: Vec<u32> = d["index"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_u64())
                        .map(|n| n as u32)
                        .collect()
                })
                .unwrap_or_default();
            Some(VideoShotData {
                img_x_len: d["img_x_len"].as_u64().unwrap_or(10).max(1) as u32,
                img_y_len: d["img_y_len"].as_u64().unwrap_or(10).max(1) as u32,
                img_x_size: d["img_x_size"].as_u64().unwrap_or(160).max(16) as u32,
                img_y_size: d["img_y_size"].as_u64().unwrap_or(90).max(16) as u32,
                images,
                index_sec,
            })
        })
    }

    /// Fetches WebMask portrait anti-block binary segment for a video if available on Bilibili.
    pub fn fetch_webmask_segment_bytes(&self, bvid: &str, cid: u64) -> Option<Vec<u8>> {
        if bvid.is_empty() || cid == 0 {
            return None;
        }
        self.rt.block_on(async {
            let v = self
                .get_wbi_json(
                    "https://api.bilibili.com/x/player/wbi/v2",
                    &[("bvid".into(), bvid.to_string()), ("cid".into(), cid.to_string())],
                )
                .await
                .ok()?;
            let mask_url = v["data"]["dm_mask"]["mask_url"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(normalize_https)?;
            let resp = self
                .raw_http
                .get(&mask_url)
                .header("Range", "bytes=0-524287")
                .timeout(std::time::Duration::from_secs(6))
                .send()
                .await
                .ok()?;
            let bytes = resp.bytes().await.ok()?;
            if bytes.len() < 32 {
                return None;
            }
            Some(bytes.to_vec())
        })
    }

    // ========================================================================
    // M4-2: Personal Library — Watch History (w/ Resume), Watch Later, Favorites
    // ========================================================================

    pub fn fetch_history(
        &self,
        max: i64,
        view_at: i64,
    ) -> Result<(Vec<HistoryItem>, i64, i64), String> {
        if !self.is_logged_in_cached() {
            return Err("请先扫码登录 B 站账号以查看历史记录与断点续播".into());
        }
        self.rt.block_on(async {
            let url = format!(
                "https://api.bilibili.com/x/web-interface/history/cursor?max={max}&view_at={view_at}&type=archive&ps=24"
            );
            let v = self.get_json(&url).await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("获取历史记录失败").to_string());
            }
            let next_max = v["data"]["cursor"]["max"].as_i64().unwrap_or(0);
            let next_view_at = v["data"]["cursor"]["view_at"].as_i64().unwrap_or(0);
            let mut out = Vec::new();
            if let Some(list) = v["data"]["list"].as_array() {
                for item in list {
                    let h = &item["history"];
                    let bvid = h["bvid"].as_str().unwrap_or("");
                    if bvid.is_empty() {
                        continue;
                    }
                    let oid = h["oid"].as_u64().unwrap_or(0);
                    let kid = item["kid"].as_i64().unwrap_or(oid as i64);
                    let business = h["business"].as_str().unwrap_or("archive").to_string();
                    out.push(HistoryItem {
                        kid,
                        business,
                        bvid: bvid.to_string(),
                        aid: oid,
                        cid: h["cid"].as_u64().unwrap_or(0),
                        title: item["title"].as_str().unwrap_or("").to_string(),
                        cover_url: normalize_https(item["cover"].as_str().unwrap_or("")),
                        up_name: item["author_name"].as_str().unwrap_or("UP主").to_string(),
                        up_mid: item["author_mid"].as_u64().unwrap_or(0),
                        progress_sec: item["progress"].as_i64().unwrap_or(0),
                        duration_sec: item["duration"].as_u64().unwrap_or(0),
                        view_at: item["view_at"].as_i64().unwrap_or(0),
                        tag_name: item["tag_name"].as_str().unwrap_or("视频").to_string(),
                    });
                }
            }
            Ok((out, next_max, next_view_at))
        })
    }

    pub fn delete_history_item(&self, business: &str, kid: i64) -> Result<(), String> {
        let csrf = self.csrf_token()?;
        self.rt.block_on(async {
            let v = self
                .post_form(
                    "https://api.bilibili.com/x/v2/history/delete",
                    &[
                        ("kid", format!("{business}_{kid}")),
                        ("csrf", csrf),
                    ],
                )
                .await?;
            if v["code"].as_i64() == Some(0) {
                Ok(())
            } else {
                Err(v["message"].as_str().unwrap_or("删除历史失败").to_string())
            }
        })
    }

    pub fn fetch_watch_later(&self) -> Result<Vec<FeedVideo>, String> {
        if !self.is_logged_in_cached() {
            return Err("请先扫码登录 B 站账号以查看稍后再看".into());
        }
        self.rt.block_on(async {
            let v = self
                .get_json("https://api.bilibili.com/x/v2/history/toview/web")
                .await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("获取稍后再看失败").to_string());
            }
            let mut out = Vec::new();
            if let Some(list) = v["data"]["list"].as_array() {
                for item in list {
                    let bvid = item["bvid"].as_str().unwrap_or("");
                    if bvid.is_empty() {
                        continue;
                    }
                    out.push(FeedVideo {
                        bvid: bvid.to_string(),
                        aid: item["aid"].as_u64().unwrap_or(0),
                        cid: item["cid"].as_u64().unwrap_or(0),
                        title: item["title"].as_str().unwrap_or("").to_string(),
                        cover_url: normalize_https(item["pic"].as_str().unwrap_or("")),
                        up_name: item["owner"]["name"].as_str().unwrap_or("UP主").to_string(),
                        up_mid: item["owner"]["mid"].as_u64().unwrap_or(0),
                        up_face: normalize_https(item["owner"]["face"].as_str().unwrap_or("")),
                        views: item["stat"]["view"].as_u64().unwrap_or(0),
                        danmaku_count: item["stat"]["danmaku"].as_u64().unwrap_or(0),
                        duration_sec: item["duration"].as_u64().unwrap_or(0),
                        pubdate: item["pubdate"].as_i64().unwrap_or(0),
                        pub_time_text: String::new(),
                        badge: "稍后再看".into(),
                    });
                }
            }
            Ok(out)
        })
    }

    pub fn add_watch_later(&self, bvid: &str) -> Result<(), String> {
        let csrf = self.csrf_token()?;
        self.rt.block_on(async {
            let v = self
                .post_form(
                    "https://api.bilibili.com/x/v2/history/toview/add",
                    &[("bvid", bvid.to_string()), ("csrf", csrf)],
                )
                .await?;
            if v["code"].as_i64() == Some(0) {
                Ok(())
            } else {
                Err(v["message"].as_str().unwrap_or("加入稍后再看失败").to_string())
            }
        })
    }

    pub fn remove_watch_later(&self, aid: u64) -> Result<(), String> {
        let csrf = self.csrf_token()?;
        self.rt.block_on(async {
            let v = self
                .post_form(
                    "https://api.bilibili.com/x/v2/history/toview/del",
                    &[("aid", aid.to_string()), ("csrf", csrf)],
                )
                .await?;
            if v["code"].as_i64() == Some(0) {
                Ok(())
            } else {
                Err(v["message"].as_str().unwrap_or("移出稍后再看失败").to_string())
            }
        })
    }

    pub fn fetch_fav_folders(&self) -> Result<Vec<FavFolder>, String> {
        if !self.is_logged_in_cached() {
            return Err("请先扫码登录 B 站账号以查看收藏夹".into());
        }
        let mid = self.current_uid();
        if mid == 0 {
            return Err("未检测到账号 UID，请重新登录".into());
        }
        self.rt.block_on(async {
            let v = self
                .get_json(&format!(
                    "https://api.bilibili.com/x/v3/fav/folder/created/list-all?up_mid={mid}"
                ))
                .await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("获取收藏夹列表失败").to_string());
            }
            let mut out = Vec::new();
            if let Some(arr) = v["data"]["list"].as_array() {
                for f in arr {
                    let id = f["id"].as_u64().unwrap_or(0);
                    if id == 0 {
                        continue;
                    }
                    out.push(FavFolder {
                        id,
                        title: f["title"].as_str().unwrap_or("默认收藏夹").to_string(),
                        media_count: f["media_count"].as_u64().unwrap_or(0),
                    });
                }
            }
            Ok(out)
        })
    }

    pub fn fetch_fav_medias(&self, media_id: u64, pn: u32) -> Result<(Vec<FeedVideo>, bool), String> {
        self.rt.block_on(async {
            let url = format!(
                "https://api.bilibili.com/x/v3/fav/resource/list?media_id={media_id}&pn={}&ps=20&platform=web",
                pn.max(1)
            );
            let v = self.get_json(&url).await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("获取收藏夹内容失败").to_string());
            }
            let has_more = v["data"]["has_more"].as_bool().unwrap_or(false);
            let mut out = Vec::new();
            if let Some(arr) = v["data"]["medias"].as_array() {
                for item in arr {
                    let bvid = item["bvid"].as_str().unwrap_or("");
                    if bvid.is_empty() {
                        continue;
                    }
                    out.push(FeedVideo {
                        bvid: bvid.to_string(),
                        aid: item["id"].as_u64().unwrap_or(0),
                        cid: 0,
                        title: item["title"].as_str().unwrap_or("").to_string(),
                        cover_url: normalize_https(item["cover"].as_str().unwrap_or("")),
                        up_name: item["upper"]["name"].as_str().unwrap_or("UP主").to_string(),
                        up_mid: item["upper"]["mid"].as_u64().unwrap_or(0),
                        up_face: normalize_https(item["upper"]["face"].as_str().unwrap_or("")),
                        views: item["cnt_info"]["play"].as_u64().unwrap_or(0),
                        danmaku_count: item["cnt_info"]["danmaku"].as_u64().unwrap_or(0),
                        duration_sec: item["duration"].as_u64().unwrap_or(0),
                        pubdate: item["pubtime"].as_i64().unwrap_or(0),
                        pub_time_text: String::new(),
                        badge: "收藏".into(),
                    });
                }
            }
            Ok((out, has_more))
        })
    }

    // ========================================================================
    // M4-3: UP Creator Space (Profile + Searchable Paginated Video Archive)
    // ========================================================================

    pub fn fetch_up_card(&self, mid: u64) -> Result<UpSpaceProfile, String> {
        self.rt.block_on(async {
            let url = format!("https://api.bilibili.com/x/web-interface/card?mid={mid}&photo=false");
            let v = self.get_json(&url).await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("获取 UP 主信息失败").to_string());
            }
            let d = &v["data"];
            let card = &d["card"];
            Ok(UpSpaceProfile {
                mid,
                uname: card["name"].as_str().unwrap_or("UP主").to_string(),
                face: normalize_https(card["face"].as_str().unwrap_or("")),
                sign: card["sign"].as_str().unwrap_or("").to_string(),
                fans: d["follower"].as_u64().unwrap_or(0),
                following: card["attention"].as_u64().unwrap_or(0),
                archive_count: d["archive_count"].as_u64().unwrap_or(0),
                is_following: d["following"].as_bool().unwrap_or(false),
                level: card["level_info"]["current_level"].as_u64().unwrap_or(0) as u8,
            })
        })
    }

    pub fn fetch_up_videos(
        &self,
        mid: u64,
        pn: u32,
        keyword: &str,
    ) -> Result<(Vec<FeedVideo>, bool), String> {
        self.rt.block_on(async {
            let mut params = vec![
                ("mid".into(), mid.to_string()),
                ("ps".into(), "20".into()),
                ("pn".into(), pn.max(1).to_string()),
                ("order".into(), "pubdate".into()),
                ("tid".into(), "0".into()),
            ];
            if !keyword.trim().is_empty() {
                params.push(("keyword".into(), keyword.trim().to_string()));
            }
            let v = self
                .get_wbi_json("https://api.bilibili.com/x/space/wbi/arc/search", &params)
                .await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("获取 UP 主投稿失败").to_string());
            }
            let total = v["data"]["page"]["count"].as_u64().unwrap_or(0);
            let has_more = (pn as u64 * 20) < total;
            let mut out = Vec::new();
            if let Some(arr) = v["data"]["list"]["vlist"].as_array() {
                for item in arr {
                    let bvid = item["bvid"].as_str().unwrap_or("");
                    if bvid.is_empty() {
                        continue;
                    }
                    out.push(FeedVideo {
                        bvid: bvid.to_string(),
                        aid: item["aid"].as_u64().unwrap_or(0),
                        cid: 0,
                        title: item["title"].as_str().unwrap_or("").to_string(),
                        cover_url: normalize_https(item["pic"].as_str().unwrap_or("")),
                        up_name: item["author"].as_str().unwrap_or("UP主").to_string(),
                        up_mid: item["mid"].as_u64().unwrap_or(mid),
                        up_face: String::new(),
                        views: item["play"].as_u64().unwrap_or(0),
                        danmaku_count: item["video_review"].as_u64().unwrap_or(0),
                        duration_sec: parse_duration_str(item["length"].as_str().unwrap_or("0:00")),
                        pubdate: item["created"].as_i64().unwrap_or(0),
                        pub_time_text: String::new(),
                        badge: "投稿".into(),
                    });
                }
            }
            Ok((out, has_more))
        })
    }

    // ========================================================================
    // M4-4: Rich Dynamic Feed (All / Video / Draw & Forward / Bangumi)
    // ========================================================================

    pub fn fetch_dynamic_rich(
        &self,
        tab: DynamicTab,
        host_mid: Option<u64>,
        offset: Option<&str>,
    ) -> Result<(Vec<DynamicRichItem>, Option<String>), String> {
        if !self.is_logged_in_cached() {
            return Err("请先点击左侧头像扫码登录以查看关注 UP 主动态".into());
        }
        self.rt.block_on(async {
            let mut url = format!(
                "https://api.bilibili.com/x/polymer/web-dynamic/v1/feed/all?type={}",
                tab.api_type()
            );
            if let Some(mid) = host_mid {
                url.push_str(&format!("&host_mid={mid}"));
            }
            if let Some(off) = offset.filter(|s| !s.is_empty()) {
                url.push_str(&format!("&offset={off}"));
            }
            let v = self.get_json(&url).await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("获取动态失败").to_string());
            }
            let has_more = v["data"]["has_more"].as_bool().unwrap_or(false);
            let next_offset = if has_more {
                v["data"]["offset"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
            } else {
                None
            };
            let mut out = Vec::new();
            if let Some(items) = v["data"]["items"].as_array() {
                for item in items {
                    let parsed = parse_dynamic_rich_item(item);
                    if tab == DynamicTab::Draw
                        && parsed.video.is_some()
                        && parsed.orig_author.is_none()
                    {
                        continue;
                    }
                    if parsed.video.is_none()
                        && parsed.text.is_empty()
                        && parsed.images.is_empty()
                        && parsed.orig_text.is_none()
                        && parsed.orig_video.is_none()
                    {
                        continue;
                    }
                    out.push(parsed);
                }
            }
            Ok((out, next_offset))
        })
    }

    // ========================================================================
    // M4-5: Deep Comments v2 (Hot/New + Paged + Sub-Replies + Like + Post)
    // ========================================================================

    pub fn fetch_comments_paged(
        &self,
        aid: u64,
        sort_hot: bool,
        pn: u32,
    ) -> Result<(Vec<CommentEntry>, bool), String> {
        self.rt.block_on(async {
            let sort = if sort_hot { "2" } else { "0" };
            let url = format!(
                "https://api.bilibili.com/x/v2/reply?oid={aid}&type=1&sort={sort}&ps=20&pn={}",
                pn.max(1)
            );
            let v = self.get_json(&url).await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("获取评论失败").to_string());
            }
            let mut out = Vec::new();
            if pn <= 1 {
                if let Some(arr) = v["data"]["upper"]["top"].as_object() {
                    if let Some(c) = parse_comment_obj(&Value::Object(arr.clone())) {
                        out.push(c);
                    }
                }
                if let Some(arr) = v["data"]["hots"].as_array() {
                    for r in arr {
                        if let Some(c) = parse_comment_obj(r) {
                            if !out.iter().any(|x| x.rpid == c.rpid) {
                                out.push(c);
                            }
                        }
                    }
                }
            }
            let mut batch_len = 0usize;
            if let Some(arr) = v["data"]["replies"].as_array() {
                batch_len = arr.len();
                for r in arr {
                    if let Some(c) = parse_comment_obj(r) {
                        if !out.iter().any(|x| x.rpid == c.rpid) {
                            out.push(c);
                        }
                    }
                }
            }
            Ok((out, batch_len >= 15))
        })
    }

    pub fn fetch_sub_replies(
        &self,
        aid: u64,
        root_rpid: u64,
        pn: u32,
    ) -> Result<Vec<CommentEntry>, String> {
        self.rt.block_on(async {
            let url = format!(
                "https://api.bilibili.com/x/v2/reply/reply?oid={aid}&type=1&root={root_rpid}&ps=20&pn={}",
                pn.max(1)
            );
            let v = self.get_json(&url).await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("加载楼中楼失败").to_string());
            }
            let mut out = Vec::new();
            if let Some(arr) = v["data"]["replies"].as_array() {
                for r in arr {
                    if let Some(c) = parse_comment_obj(r) {
                        out.push(c);
                    }
                }
            }
            Ok(out)
        })
    }

    pub fn like_comment(&self, aid: u64, rpid: u64, like: bool) -> Result<(), String> {
        let csrf = self.csrf_token()?;
        self.rt.block_on(async {
            let v = self
                .post_form(
                    "https://api.bilibili.com/x/v2/reply/action",
                    &[
                        ("oid", aid.to_string()),
                        ("type", "1".to_string()),
                        ("rpid", rpid.to_string()),
                        ("action", if like { "1" } else { "0" }.to_string()),
                        ("csrf", csrf),
                    ],
                )
                .await?;
            if v["code"].as_i64() == Some(0) {
                Ok(())
            } else {
                Err(v["message"].as_str().unwrap_or("评论点赞失败").to_string())
            }
        })
    }

    pub fn post_comment(
        &self,
        aid: u64,
        message: &str,
        root_rpid: u64,
        parent_rpid: u64,
    ) -> Result<CommentEntry, String> {
        let csrf = self.csrf_token()?;
        let trimmed = message.trim();
        if trimmed.is_empty() {
            return Err("评论内容不能为空".into());
        }
        self.rt.block_on(async {
            let mut form = vec![
                ("oid", aid.to_string()),
                ("type", "1".to_string()),
                ("message", trimmed.to_string()),
                ("plat", "1".to_string()),
                ("csrf", csrf),
            ];
            if root_rpid > 0 {
                form.push(("root", root_rpid.to_string()));
                form.push((
                    "parent",
                    if parent_rpid > 0 {
                        parent_rpid
                    } else {
                        root_rpid
                    }
                    .to_string(),
                ));
            }
            let v = self
                .post_form("https://api.bilibili.com/x/v2/reply/add", &form)
                .await?;
            if v["code"].as_i64() == Some(0) {
                if let Some(c) = parse_comment_obj(&v["data"]["reply"]) {
                    return Ok(c);
                }
                Ok(CommentEntry {
                    rpid: v["data"]["rpid"].as_u64().unwrap_or(0),
                    mid: self.current_uid(),
                    author: "我".into(),
                    face_url: String::new(),
                    level: 6,
                    content: trimmed.to_string(),
                    likes: 0,
                    liked: false,
                    rcount: 0,
                    ctime: std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0),
                    pictures: Vec::new(),
                })
            } else {
                Err(v["message"].as_str().unwrap_or("发表评论失败").to_string())
            }
        })
    }

    // ========================================================================
    // M4-6: Bangumi / PGC Direct Detail, PlayURL & Follow
    // ========================================================================

    pub fn fetch_bangumi_detail(&self, season_id: u64) -> Result<BangumiDetail, String> {
        self.rt.block_on(async {
            let url = format!(
                "https://api.bilibili.com/pgc/view/web/season?season_id={season_id}"
            );
            let v = self.get_json(&url).await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("获取番剧详情失败").to_string());
            }
            let r = &v["result"];
            let mut episodes = Vec::new();
            if let Some(arr) = r["episodes"].as_array() {
                for ep in arr {
                    episodes.push(BangumiEpisode {
                        ep_id: ep["id"].as_u64().unwrap_or(0),
                        aid: ep["aid"].as_u64().unwrap_or(0),
                        cid: ep["cid"].as_u64().unwrap_or(0),
                        bvid: ep["bvid"].as_str().unwrap_or("").to_string(),
                        title: ep["title"].as_str().unwrap_or("").to_string(),
                        long_title: ep["long_title"].as_str().unwrap_or("").to_string(),
                        badge: ep["badge"].as_str().unwrap_or("").to_string(),
                        duration_sec: ep["duration"].as_u64().unwrap_or(0) / 1000,
                        cover: normalize_https(ep["cover"].as_str().unwrap_or("")),
                    });
                }
            }
            let areas = r["areas"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x["name"].as_str())
                        .collect::<Vec<_>>()
                        .join(" · ")
                })
                .unwrap_or_default();
            let rating = r["rating"]["score"]
                .as_f64()
                .map(|s| format!("{s:.1}"))
                .unwrap_or_else(|| "9.5".into());
            Ok(BangumiDetail {
                season_id,
                title: r["title"].as_str().unwrap_or("番剧").to_string(),
                cover: normalize_https(r["cover"].as_str().unwrap_or("")),
                evaluate: r["evaluate"].as_str().unwrap_or("").to_string(),
                rating,
                areas,
                new_ep_desc: r["new_ep"]["desc"].as_str().unwrap_or("").to_string(),
                following: r["user_status"]["follow"].as_i64() == Some(1),
                episodes,
            })
        })
    }

    pub fn fetch_pgc_playurl(&self, ep_id: u64, cid: u64, qn: u32) -> Result<PlayUrlData, String> {
        self.rt.block_on(async {
            let url = format!(
                "https://api.bilibili.com/pgc/player/web/playurl?ep_id={ep_id}&cid={cid}&qn={qn}&fnval=4048&fourk=1&fnver=0"
            );
            let v = self.get_json(&url).await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"]
                    .as_str()
                    .unwrap_or("获取番剧播放流失败（可能需要大会员）")
                    .to_string());
            }
            let d = &v["result"];
            let quality = d["quality"].as_u64().unwrap_or(qn as u64) as u32;
            let mut videos = Vec::new();
            if let Some(arr) = d["dash"]["video"].as_array() {
                for item in arr {
                    let urls = collect_urls(item);
                    if urls.is_empty() {
                        continue;
                    }
                    let id = item["id"].as_u64().unwrap_or(0) as u32;
                    let codec_raw = item["codecs"].as_str().unwrap_or("");
                    let codec = if codec_raw.starts_with("av01") {
                        "AV1"
                    } else if codec_raw.starts_with("hev") || codec_raw.starts_with("hvc") {
                        "HEVC"
                    } else {
                        "AVC"
                    }
                    .to_string();
                    videos.push(DashStream {
                        id,
                        label: format!("{} {}", quality_label(id), codec),
                        codec,
                        bandwidth: item["bandwidth"].as_u64().unwrap_or(0),
                        width: item["width"].as_u64().unwrap_or(0) as u32,
                        height: item["height"].as_u64().unwrap_or(0) as u32,
                        fps: item["frameRate"].as_str().unwrap_or("24").to_string(),
                        urls,
                    });
                }
            }
            videos.sort_by(|a, b| {
                b.id.cmp(&a.id)
                    .then_with(|| codec_rank(&b.codec).cmp(&codec_rank(&a.codec)))
                    .then_with(|| b.bandwidth.cmp(&a.bandwidth))
            });
            let mut audios = Vec::new();
            if let Some(arr) = d["dash"]["audio"].as_array() {
                for item in arr {
                    let urls = collect_urls(item);
                    if urls.is_empty() {
                        continue;
                    }
                    audios.push(DashStream {
                        id: item["id"].as_u64().unwrap_or(30280) as u32,
                        label: format!(
                            "{}k AAC",
                            item["bandwidth"].as_u64().unwrap_or(128000) / 1000
                        ),
                        codec: "AAC".into(),
                        bandwidth: item["bandwidth"].as_u64().unwrap_or(0),
                        width: 0,
                        height: 0,
                        fps: String::new(),
                        urls,
                    });
                }
            }
            audios.sort_by(|a, b| b.bandwidth.cmp(&a.bandwidth));
            let mut durl_fallback = Vec::new();
            if let Some(arr) = d["durl"].as_array() {
                if let Some(u) = arr.first().and_then(|x| x["url"].as_str()) {
                    durl_fallback.push(u.to_string());
                }
            }
            Ok(PlayUrlData {
                quality,
                videos,
                audios,
                durl_fallback,
                volume: None,
            })
        })
    }

    pub fn toggle_follow_bangumi(&self, season_id: u64, follow: bool) -> Result<(), String> {
        let csrf = self.csrf_token()?;
        let endpoint = if follow {
            "https://api.bilibili.com/pgc/web/follow/add"
        } else {
            "https://api.bilibili.com/pgc/web/follow/del"
        };
        self.rt.block_on(async {
            let v = self
                .post_form(
                    endpoint,
                    &[("season_id", season_id.to_string()), ("csrf", csrf)],
                )
                .await?;
            if v["code"].as_i64() == Some(0) {
                Ok(())
            } else {
                Err(v["message"].as_str().unwrap_or("追番操作失败").to_string())
            }
        })
    }

    /// Checks latest GitHub release/commit status for BiliPaw About page.
    pub fn check_latest_github_version(&self) -> Result<String, String> {
        self.rt.block_on(async {
            let resp = self
                .http
                .get("https://github.com/Coucou1818/bilipaw/releases/latest")
                .timeout(std::time::Duration::from_secs(6))
                .send()
                .await
                .map_err(|e| format!("无法连接 GitHub: {e}"))?;
            let final_url = resp.url().to_string();
            if let Some(tag) = final_url.split("/tag/").nth(1) {
                Ok(format!("最新 Release：{tag}"))
            } else {
                Ok("已是最新主线构建版（BiliPaw · main）".into())
            }
        })
    }
}

fn parse_comment_obj(r: &Value) -> Option<CommentEntry> {
    let content = r["content"]["message"].as_str()?.trim();
    if content.is_empty() {
        return None;
    }
    Some(CommentEntry {
        rpid: r["rpid"].as_u64().unwrap_or(0),
        mid: r["mid"].as_u64().unwrap_or(0),
        author: r["member"]["uname"].as_str().unwrap_or("用户").to_string(),
        face_url: normalize_https(r["member"]["avatar"].as_str().unwrap_or("")),
        level: r["member"]["level_info"]["current_level"]
            .as_u64()
            .unwrap_or(0) as u8,
        content: content.to_string(),
        likes: r["like"].as_u64().unwrap_or(0),
        liked: r["action"].as_i64() == Some(1),
        rcount: r["rcount"].as_u64().unwrap_or(0),
        ctime: r["ctime"].as_i64().unwrap_or(0),
        pictures: r["content"]["pictures"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|p| p["img_src"].as_str())
                    .map(normalize_https)
                    .collect()
            })
            .unwrap_or_default(),
    })
}

fn parse_dynamic_rich_item(item: &Value) -> DynamicRichItem {
    let kind = item["type"].as_str().unwrap_or("").to_string();
    let author = &item["modules"]["module_author"];
    let dyn_mod = &item["modules"]["module_dynamic"];
    let stat = &item["modules"]["module_stat"];
    let major = &dyn_mod["major"];

    let author_name = author["name"].as_str().unwrap_or("UP主").to_string();
    let author_mid = author["mid"].as_u64().unwrap_or(0);
    let author_face = normalize_https(author["face"].as_str().unwrap_or(""));
    let pubdate = author["pub_ts"]
        .as_i64()
        .or_else(|| author["pub_ts"].as_str().and_then(|s| s.parse::<i64>().ok()))
        .unwrap_or(0);
    let pub_time = author["pub_time"]
        .as_str()
        .unwrap_or("")
        .trim()
        .to_string();

    let mut text = dyn_mod["desc"]["text"]
        .as_str()
        .unwrap_or("")
        .trim()
        .to_string();
    let opus_title = major["opus"]["title"].as_str().unwrap_or("").trim();
    let opus_summary = major["opus"]["summary"]["text"].as_str().unwrap_or("").trim();
    if text.is_empty() {
        if !opus_title.is_empty() && !opus_summary.is_empty() && opus_summary != opus_title {
            text = format!("{opus_title} — {opus_summary}");
        } else if !opus_title.is_empty() {
            text = opus_title.to_string();
        } else if !opus_summary.is_empty() {
            text = opus_summary.to_string();
        } else if let Some(art_title) = major["article"]["title"].as_str() {
            text = art_title.trim().to_string();
        }
    }

    let mut images = Vec::new();
    if let Some(arr) = major["draw"]["items"].as_array() {
        for p in arr {
            if let Some(src) = p["src"].as_str() {
                images.push(normalize_https(src));
            }
        }
    }
    if images.is_empty() {
        if let Some(arr) = major["opus"]["pics"].as_array() {
            for p in arr {
                if let Some(src) = p["url"].as_str() {
                    images.push(normalize_https(src));
                }
            }
        }
    }

    let video = parse_major_video(
        major,
        &author_name,
        author_mid,
        &author_face,
        pubdate,
        &pub_time,
    );

    let orig = &item["orig"];
    let orig_author = orig["modules"]["module_author"]["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let orig_text = orig["modules"]["module_dynamic"]["desc"]["text"]
        .as_str()
        .or_else(|| orig["modules"]["module_dynamic"]["major"]["opus"]["summary"]["text"].as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let orig_video = if orig.is_object() {
        let oa = orig["modules"]["module_author"]["name"]
            .as_str()
            .unwrap_or("原UP主");
        let om = orig["modules"]["module_author"]["mid"].as_u64().unwrap_or(0);
        let of = normalize_https(
            orig["modules"]["module_author"]["face"]
                .as_str()
                .unwrap_or(""),
        );
        parse_major_video(
            &orig["modules"]["module_dynamic"]["major"],
            oa,
            om,
            &of,
            0,
            "",
        )
    } else {
        None
    };

    DynamicRichItem {
        id_str: item["id_str"].as_str().unwrap_or("").to_string(),
        kind,
        author_name,
        author_mid,
        author_face,
        pub_time: if pub_time.is_empty() {
            format_relative_time(pubdate)
        } else {
            pub_time
        },
        text,
        images,
        video,
        orig_author,
        orig_text,
        orig_video,
        likes: stat["like"]["count"].as_u64().unwrap_or(0),
        comments: stat["comment"]["count"].as_u64().unwrap_or(0),
        forwards: stat["forward"]["count"].as_u64().unwrap_or(0),
    }
}

fn parse_major_video(
    major: &Value,
    up_name: &str,
    up_mid: u64,
    up_face: &str,
    pubdate: i64,
    pub_time: &str,
) -> Option<FeedVideo> {
    let archive = &major["archive"];
    if let Some(bvid) = archive["bvid"].as_str().filter(|s| !s.is_empty()) {
        return Some(FeedVideo {
            bvid: bvid.to_string(),
            aid: archive["aid"]
                .as_str()
                .and_then(|s| s.parse::<u64>().ok())
                .or_else(|| archive["aid"].as_u64())
                .unwrap_or(0),
            cid: 0,
            title: archive["title"].as_str().unwrap_or("").to_string(),
            cover_url: normalize_https(archive["cover"].as_str().unwrap_or("")),
            up_name: up_name.to_string(),
            up_mid,
            up_face: up_face.to_string(),
            views: parse_cn_count(archive["stat"]["play"].as_str().unwrap_or("0")),
            danmaku_count: parse_cn_count(archive["stat"]["danmaku"].as_str().unwrap_or("0")),
            duration_sec: parse_duration_str(
                archive["duration_text"].as_str().unwrap_or("0:00"),
            ),
            pubdate,
            pub_time_text: pub_time.to_string(),
            badge: archive["badge"]["text"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or("动态")
                .to_string(),
        });
    }
    let pgc = &major["pgc"];
    if let Some(title) = pgc["title"].as_str().filter(|s| !s.is_empty()) {
        return Some(FeedVideo {
            bvid: String::new(),
            aid: pgc["epid"].as_u64().unwrap_or(0),
            cid: pgc["season_id"].as_u64().unwrap_or(0),
            title: title.to_string(),
            cover_url: normalize_https(pgc["cover"].as_str().unwrap_or("")),
            up_name: up_name.to_string(),
            up_mid,
            up_face: up_face.to_string(),
            views: parse_cn_count(pgc["stat"]["play"].as_str().unwrap_or("0")),
            danmaku_count: parse_cn_count(pgc["stat"]["danmaku"].as_str().unwrap_or("0")),
            duration_sec: 0,
            pubdate,
            pub_time_text: pub_time.to_string(),
            badge: pgc["badge"]["text"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or("番剧")
                .to_string(),
        });
    }
    None
}
