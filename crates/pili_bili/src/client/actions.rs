use serde_json::Value;

use crate::models::*;
use super::{normalize_https, parse_cn_count, parse_duration_str, BiliClient};

impl BiliClient {
    // ========================================================================
    // M3 Account Interactions (Like / Coin / Fav / Follow / Send Danmaku / Heartbeat)
    // ========================================================================

    pub fn fetch_video_relation(&self, bvid: &str, aid: u64, up_mid: u64) -> VideoRelation {
        if !self.is_logged_in_cached() {
            return VideoRelation::default();
        }
        self.rt.block_on(async {
            let mut rel = VideoRelation::default();
            if let Ok(v) = self
                .get_json(&format!(
                    "https://api.bilibili.com/x/web-interface/archive/has/like?bvid={bvid}"
                ))
                .await
            {
                rel.liked = v["data"].as_i64() == Some(1);
            }
            if let Ok(v) = self
                .get_json(&format!(
                    "https://api.bilibili.com/x/web-interface/archive/coins?bvid={bvid}"
                ))
                .await
            {
                rel.coins = v["data"]["multiply"].as_u64().unwrap_or(0) as u8;
            }
            if aid > 0 {
                if let Ok(v) = self
                    .get_json(&format!(
                        "https://api.bilibili.com/x/v2/fav/video/favoured?aid={aid}"
                    ))
                    .await
                {
                    rel.favored = v["data"]["favoured"].as_bool().unwrap_or(false);
                }
            }
            if up_mid > 0 {
                if let Ok(v) = self
                    .get_json(&format!(
                        "https://api.bilibili.com/x/relation?fid={up_mid}"
                    ))
                    .await
                {
                    let attr = v["data"]["attribute"].as_i64().unwrap_or(0);
                    rel.following = attr == 2 || attr == 6;
                }
            }
            rel
        })
    }

    pub fn like_video(&self, aid: u64, like: bool) -> Result<(), String> {
        let csrf = self.csrf_token()?;
        self.rt.block_on(async {
            let v = self
                .post_form(
                    "https://api.bilibili.com/x/web-interface/archive/like",
                    &[
                        ("aid", aid.to_string()),
                        ("like", if like { "1" } else { "2" }.to_string()),
                        ("csrf", csrf),
                    ],
                )
                .await?;
            match v["code"].as_i64() {
                Some(0) | Some(65006) => Ok(()),
                _ => Err(v["message"].as_str().unwrap_or("点赞操作失败").to_string()),
            }
        })
    }

    pub fn coin_video(&self, aid: u64, multiply: u8) -> Result<(), String> {
        let csrf = self.csrf_token()?;
        self.rt.block_on(async {
            let v = self
                .post_form(
                    "https://api.bilibili.com/x/web-interface/coin/add",
                    &[
                        ("aid", aid.to_string()),
                        ("multiply", multiply.clamp(1, 2).to_string()),
                        ("select_like", "1".to_string()),
                        ("csrf", csrf),
                    ],
                )
                .await?;
            match v["code"].as_i64() {
                Some(0) => Ok(()),
                _ => Err(v["message"].as_str().unwrap_or("投币失败").to_string()),
            }
        })
    }

    pub fn toggle_fav_video(&self, aid: u64, add: bool) -> Result<(), String> {
        let csrf = self.csrf_token()?;
        let mid = self.current_uid();
        if mid == 0 {
            return Err("请先扫码登录 B 站账号".into());
        }
        self.rt.block_on(async {
            let folders = self
                .get_json(&format!(
                    "https://api.bilibili.com/x/v3/fav/folder/created/list-all?up_mid={mid}"
                ))
                .await?;
            let mlid = folders["data"]["list"]
                .as_array()
                .and_then(|arr| arr.first())
                .and_then(|f| f["id"].as_u64())
                .ok_or_else(|| "未找到默认收藏夹".to_string())?;
            let (add_ids, del_ids) = if add {
                (mlid.to_string(), String::new())
            } else {
                (String::new(), mlid.to_string())
            };
            let v = self
                .post_form(
                    "https://api.bilibili.com/x/v3/fav/resource/deal",
                    &[
                        ("rid", aid.to_string()),
                        ("type", "2".to_string()),
                        ("add_media_ids", add_ids),
                        ("del_media_ids", del_ids),
                        ("csrf", csrf),
                    ],
                )
                .await?;
            if v["code"].as_i64() == Some(0) {
                Ok(())
            } else {
                Err(v["message"].as_str().unwrap_or("收藏操作失败").to_string())
            }
        })
    }

    pub fn follow_user(&self, fid: u64, follow: bool) -> Result<(), String> {
        let csrf = self.csrf_token()?;
        self.rt.block_on(async {
            let v = self
                .post_form(
                    "https://api.bilibili.com/x/relation/modify",
                    &[
                        ("fid", fid.to_string()),
                        ("act", if follow { "1" } else { "2" }.to_string()),
                        ("re_src", "11".to_string()),
                        ("csrf", csrf),
                    ],
                )
                .await?;
            if v["code"].as_i64() == Some(0) {
                Ok(())
            } else {
                Err(v["message"].as_str().unwrap_or("关注操作失败").to_string())
            }
        })
    }

    pub fn send_danmaku(
        &self,
        aid: u64,
        cid: u64,
        progress_ms: u64,
        msg: &str,
        color: u32,
    ) -> Result<(), String> {
        let csrf = self.csrf_token()?;
        let trimmed = msg.trim();
        if trimmed.is_empty() {
            return Err("弹幕内容不能为空".into());
        }
        let rnd = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_micros())
            .unwrap_or(0);
        self.rt.block_on(async {
            let v = self
                .post_form(
                    "https://api.bilibili.com/x/v2/dm/post",
                    &[
                        ("type", "1".to_string()),
                        ("oid", cid.to_string()),
                        ("msg", trimmed.to_string()),
                        ("aid", aid.to_string()),
                        ("progress", progress_ms.to_string()),
                        ("color", color.to_string()),
                        ("fontsize", "25".to_string()),
                        ("pool", "0".to_string()),
                        ("mode", "1".to_string()),
                        ("rnd", rnd.to_string()),
                        ("csrf", csrf),
                    ],
                )
                .await?;
            if v["code"].as_i64() == Some(0) {
                Ok(())
            } else {
                Err(v["message"].as_str().unwrap_or("发送弹幕失败").to_string())
            }
        })
    }

    pub fn report_heartbeat(&self, aid: u64, cid: u64, played_time_sec: u64) -> Result<(), String> {
        let Ok(csrf) = self.csrf_token() else {
            return Ok(());
        };
        self.rt.block_on(async {
            let _ = self
                .post_form(
                    "https://api.bilibili.com/x/click-interface/web/heartbeat",
                    &[
                        ("aid", aid.to_string()),
                        ("cid", cid.to_string()),
                        ("played_time", played_time_sec.to_string()),
                        ("realtime", played_time_sec.to_string()),
                        ("play_type", "0".to_string()),
                        ("type", "3".to_string()),
                        ("csrf", csrf),
                    ],
                )
                .await;
            Ok(())
        })
    }

    // ========================================================================
    // M3 Dynamic Video Feed, Bangumi Ranking & Live Rooms + High-Concurrency Danmaku Auth
    // ========================================================================

    pub fn fetch_dynamic_portal(&self) -> Result<Vec<DynamicUpItem>, String> {
        if !self.is_logged_in_cached() {
            return Ok(Vec::new());
        }
        self.rt.block_on(async {
            let v = self
                .get_json("https://api.bilibili.com/x/polymer/web-dynamic/v1/portal")
                .await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("获取关注 UP 主列表失败").to_string());
            }

            let mut out: Vec<DynamicUpItem> = Vec::new();
            let mut seen = std::collections::HashSet::new();

            // 1. Live followed UPs first (sorted to front with LIVE status & room_id)
            if let Some(live_items) = v["data"]["live_users"]["items"].as_array() {
                for item in live_items {
                    let mid = item["mid"].as_u64().unwrap_or(0);
                    if mid == 0 || !seen.insert(mid) {
                        continue;
                    }
                    let room_id = item["room_id"]
                        .as_i64()
                        .filter(|&r| r > 0)
                        .or_else(|| {
                            item["jump_url"]
                                .as_str()
                                .and_then(extract_room_id_from_jump_url)
                        })
                        .unwrap_or(0);
                    out.push(DynamicUpItem {
                        mid,
                        uname: item["uname"].as_str().unwrap_or("主播").to_string(),
                        face: normalize_https(item["face"].as_str().unwrap_or("")),
                        has_update: false,
                        is_live: true,
                        live_room_id: room_id,
                        live_title: item["title"].as_str().unwrap_or("直播中").to_string(),
                    });
                }
            }

            // 2. Followed UPs from dynamic up_list (marking unread dot & merging live UPs)
            if let Some(up_list) = v["data"]["up_list"].as_array() {
                for item in up_list {
                    let mid = item["mid"].as_u64().unwrap_or(0);
                    if mid == 0 {
                        continue;
                    }
                    let has_update = item["has_update"].as_bool().unwrap_or(false);
                    if let Some(existing) = out.iter_mut().find(|u| u.mid == mid) {
                        existing.has_update = has_update;
                        if existing.face.is_empty() {
                            existing.face = normalize_https(item["face"].as_str().unwrap_or(""));
                        }
                        continue;
                    }
                    seen.insert(mid);
                    out.push(DynamicUpItem {
                        mid,
                        uname: item["uname"].as_str().unwrap_or("UP主").to_string(),
                        face: normalize_https(item["face"].as_str().unwrap_or("")),
                        has_update,
                        is_live: false,
                        live_room_id: 0,
                        live_title: String::new(),
                    });
                }
            }

            Ok(out)
        })
    }

    pub fn fetch_dynamic_videos(
        &self,
        host_mid: Option<u64>,
        offset: Option<&str>,
    ) -> Result<(Vec<FeedVideo>, Option<String>), String> {
        if !self.is_logged_in_cached() {
            return Err("请先点击左侧头像扫码登录以查看关注 UP 主动态".into());
        }
        self.rt.block_on(async {
            let mut url =
                "https://api.bilibili.com/x/polymer/web-dynamic/v1/feed/all?type=video".to_string();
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
                    let author = &item["modules"]["module_author"];
                    let archive = &item["modules"]["module_dynamic"]["major"]["archive"];
                    let bvid = archive["bvid"].as_str().unwrap_or("");
                    if bvid.is_empty() {
                        continue;
                    }
                    let views_raw = archive["stat"]["play"].as_str().unwrap_or("0");
                    let views = parse_cn_count(views_raw);
                    let pubdate = author["pub_ts"]
                        .as_i64()
                        .or_else(|| author["pub_ts"].as_str().and_then(|s| s.parse::<i64>().ok()))
                        .unwrap_or(0);
                    let pub_time_text = author["pub_time"]
                        .as_str()
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let badge = archive["badge"]["text"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("动态")
                        .to_string();
                    out.push(FeedVideo {
                        bvid: bvid.to_string(),
                        aid: archive["aid"]
                            .as_str()
                            .and_then(|s| s.parse::<u64>().ok())
                            .or_else(|| archive["aid"].as_u64())
                            .unwrap_or(0),
                        cid: 0,
                        title: archive["title"].as_str().unwrap_or("").to_string(),
                        cover_url: normalize_https(archive["cover"].as_str().unwrap_or("")),
                        up_name: author["name"].as_str().unwrap_or("UP主").to_string(),
                        up_mid: author["mid"].as_u64().unwrap_or(0),
                        up_face: normalize_https(author["face"].as_str().unwrap_or("")),
                        views,
                        danmaku_count: parse_cn_count(
                            archive["stat"]["danmaku"].as_str().unwrap_or("0"),
                        ),
                        duration_sec: parse_duration_str(
                            archive["duration_text"].as_str().unwrap_or("0:00"),
                        ),
                        pubdate,
                        pub_time_text,
                        badge,
                    });
                }
            }
            Ok((out, next_offset))
        })
    }

    pub fn fetch_bangumi_ranking(&self) -> Result<Vec<BangumiRankItem>, String> {
        self.rt.block_on(async {
            let v = self
                .get_json("https://api.bilibili.com/pgc/web/rank/list?day=3&season_type=1")
                .await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("获取番剧榜失败").to_string());
            }
            let mut out = Vec::new();
            if let Some(list) = v["result"]["list"].as_array() {
                for item in list.iter().take(20) {
                    let title = item["title"].as_str().unwrap_or("");
                    if title.is_empty() {
                        continue;
                    }
                    out.push(BangumiRankItem {
                        season_id: item["season_id"].as_u64().unwrap_or(0),
                        title: title.to_string(),
                        cover: normalize_https(item["cover"].as_str().unwrap_or("")),
                        new_ep_desc: item["new_ep"]["index_show"]
                            .as_str()
                            .unwrap_or("热播中")
                            .to_string(),
                        rating: item["rating"].as_str().unwrap_or("9.5").to_string(),
                        views: item["stat"]["view"].as_u64().unwrap_or(0),
                        badge: item["badge"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .unwrap_or("番剧")
                            .to_string(),
                    });
                }
            }
            Ok(out)
        })
    }

    pub fn fetch_live_rooms(&self, page: u32) -> Result<Vec<LiveRoomItem>, String> {
        self.rt.block_on(async {
            // Try WBI-signed second/getList first (Bilibili requires WBI to avoid -352)
            let v = match self
                .get_wbi_json(
                    "https://api.live.bilibili.com/xlive/web-interface/v1/second/getList",
                    &[
                        ("platform".into(), "web".into()),
                        ("parent_area_id".into(), "0".into()),
                        ("area_id".into(), "0".into()),
                        ("sort_type".into(), "online".into()),
                        ("page".into(), page.max(1).to_string()),
                        ("web_location".into(), "444.253".into()),
                    ],
                )
                .await
            {
                Ok(j) if j["code"].as_i64() == Some(0) => j,
                _ => {
                    // Fallback to web room list by area (hot live rooms)
                    self.get_wbi_json(
                        "https://api.live.bilibili.com/room/v3/area/getRoomList",
                        &[
                            ("platform".into(), "web".into()),
                            ("parent_area_id".into(), "0".into()),
                            ("area_id".into(), "0".into()),
                            ("sort_type".into(), "online".into()),
                            ("page".into(), page.max(1).to_string()),
                            ("page_size".into(), "20".into()),
                        ],
                    )
                    .await?
                }
            };
            let mut out = Vec::new();
            if let Some(list) = v["data"]["list"].as_array() {
                for item in list {
                    let room_id = item["roomid"].as_i64().unwrap_or(0);
                    if room_id <= 0 {
                        continue;
                    }
                    out.push(LiveRoomItem {
                        room_id,
                        uid: item["uid"].as_u64().unwrap_or(0),
                        title: item["title"].as_str().unwrap_or("直播中").to_string(),
                        uname: item["uname"].as_str().unwrap_or("主播").to_string(),
                        face: normalize_https(item["face"].as_str().unwrap_or("")),
                        cover: normalize_https(
                            item["cover"]
                                .as_str()
                                .filter(|s| !s.is_empty())
                                .or_else(|| item["system_cover"].as_str())
                                .or_else(|| item["user_cover"].as_str())
                                .unwrap_or(""),
                        ),
                        area_name: item["area_name"].as_str().unwrap_or("直播").to_string(),
                        online: item["online"].as_u64().unwrap_or(0),
                    });
                }
            }
            if !out.is_empty() {
                return Ok(out);
            }
            Err(v["message"].as_str().unwrap_or("未获取到开播房间").to_string())
        })
    }

    pub fn fetch_live_play_info(&self, room_id: i64) -> Result<LivePlayInfo, String> {
        self.rt.block_on(async {
            let info_url = format!(
                "https://api.live.bilibili.com/xlive/web-room/v1/index/getInfoByRoom?room_id={room_id}"
            );
            let info = self.get_json(&info_url).await.unwrap_or(Value::Null);
            let real_room_id = info["data"]["room_info"]["room_id"]
                .as_i64()
                .unwrap_or(room_id);
            let title = info["data"]["room_info"]["title"]
                .as_str()
                .unwrap_or("B站直播间")
                .to_string();
            let uname = info["data"]["anchor_info"]["base_info"]["uname"]
                .as_str()
                .unwrap_or("主播")
                .to_string();
            let face = normalize_https(
                info["data"]["anchor_info"]["base_info"]["face"]
                    .as_str()
                    .unwrap_or(""),
            );
            let online = info["data"]["room_info"]["online"].as_u64().unwrap_or(0);

            let play_url = format!(
                "https://api.live.bilibili.com/xlive/web-room/v2/index/getRoomPlayInfo?room_id={real_room_id}&no_playurl=0&mask=1&qn=10000&platform=web&protocol=0,1&format=0,1,2&codec=0,1"
            );
            let v = self.get_json(&play_url).await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("获取直播流失败").to_string());
            }
            let live_status = v["data"]["live_status"].as_i64().unwrap_or(0) as i32;
            let mut stream_urls = Vec::new();
            if let Some(streams) = v["data"]["playurl_info"]["playurl"]["stream"].as_array() {
                // Prefer http_hls (fmp4/ts) or http_stream (flv)
                for st in streams {
                    if let Some(formats) = st["format"].as_array() {
                        for fmt in formats {
                            if let Some(codecs) = fmt["codec"].as_array() {
                                for cdc in codecs {
                                    let base = cdc["base_url"].as_str().unwrap_or("");
                                    if base.is_empty() {
                                        continue;
                                    }
                                    if let Some(infos) = cdc["url_info"].as_array() {
                                        for ui in infos {
                                            let host = ui["host"].as_str().unwrap_or("");
                                            let extra = ui["extra"].as_str().unwrap_or("");
                                            if !host.is_empty() {
                                                let full = format!("{host}{base}{extra}");
                                                if !stream_urls.contains(&full) {
                                                    stream_urls.push(full);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Ok(LivePlayInfo {
                room_id: real_room_id,
                live_status,
                stream_urls,
                title,
                uname,
                face,
                online,
            })
        })
    }

    pub fn fetch_live_danmu_auth(&self, room_id: i64) -> Result<LiveDanmuAuth, String> {
        self.rt.block_on(async {
            let v = self
                .get_wbi_json(
                    "https://api.live.bilibili.com/xlive/web-room/v1/index/getDanmuInfo",
                    &[("id".into(), room_id.to_string()), ("type".into(), "0".into())],
                )
                .await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("获取弹幕服务器失败").to_string());
            }
            let token = v["data"]["token"].as_str().unwrap_or("").to_string();
            let mut servers = Vec::new();
            if let Some(hosts) = v["data"]["host_list"].as_array() {
                for h in hosts {
                    let host = h["host"].as_str().unwrap_or("");
                    let wss_port = h["wss_port"].as_u64().unwrap_or(443);
                    if !host.is_empty() {
                        servers.push(format!("wss://{host}:{wss_port}/sub"));
                    }
                }
            }
            if servers.is_empty() {
                servers.push("wss://broadcastlv.chat.bilibili.com:443/sub".into());
            }
            Ok(LiveDanmuAuth { token, servers })
        })
    }
}

fn extract_room_id_from_jump_url(url: &str) -> Option<i64> {
    let stripped = url.split('?').next().unwrap_or(url);
    stripped
        .rsplit('/')
        .next()
        .and_then(|seg| seg.parse::<i64>().ok())
        .filter(|&id| id > 0)
}
