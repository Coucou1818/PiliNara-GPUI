use serde_json::Value;

use crate::client::{normalize_https, BiliClient};
use crate::models::{
    extract_bvid, format_relative_time, AiOutlinePart, AiSummary, BccSubtitleItem, FeedVideo,
    MessageItem, MessageUnread, WeeklySeriesEntry,
};

impl BiliClient {
    /// Fetches official Bilibili AI video summary & timestamped outline (`/x/web-interface/view/conclusion/get`).
    pub fn fetch_ai_summary(
        &self,
        bvid: &str,
        cid: u64,
        up_mid: u64,
    ) -> Result<AiSummary, String> {
        let bvid = bvid.to_string();
        self.rt.block_on(async move {
            let params = [
                ("bvid".to_string(), bvid),
                ("cid".to_string(), cid.to_string()),
                ("up_mid".to_string(), up_mid.to_string()),
            ];
            let v = self
                .get_wbi_json(
                    "https://api.bilibili.com/x/web-interface/view/conclusion/get",
                    &params,
                )
                .await?;
            let code = v["code"].as_i64().unwrap_or(-1);
            if code != 0 {
                let msg = v["message"].as_str().unwrap_or("暂无 AI 总结");
                return Err(format!("AI 总结暂不可用（{msg}）"));
            }
            let mr = &v["data"]["model_result"];
            let summary = mr["summary"].as_str().unwrap_or("").trim().to_string();
            let mut outline = Vec::new();
            if let Some(arr) = mr["outline"].as_array() {
                for part in arr {
                    let title = part["title"].as_str().unwrap_or("").trim().to_string();
                    let ts = part["timestamp"].as_f64().unwrap_or(0.0);
                    let mut points = Vec::new();
                    if let Some(subs) = part["part_outline"].as_array() {
                        for s in subs {
                            let content = s["content"].as_str().unwrap_or("").trim().to_string();
                            let sts = s["timestamp"].as_f64().unwrap_or(ts);
                            if !content.is_empty() {
                                points.push((sts, content));
                            }
                        }
                    }
                    if !title.is_empty() || !points.is_empty() {
                        outline.push(AiOutlinePart {
                            title,
                            timestamp_sec: ts,
                            points,
                        });
                    }
                }
            }
            if summary.is_empty() && outline.is_empty() {
                return Err("该视频暂无官方 AI 总结（可能尚未生成或未登录）".into());
            }
            Ok(AiSummary { summary, outline })
        })
    }

    /// Fetches weekly must-watch series list (`/x/web-interface/popular/series/list`).
    pub fn fetch_weekly_series_list(&self) -> Result<Vec<WeeklySeriesEntry>, String> {
        self.rt.block_on(async {
            let v = self
                .get_json("https://api.bilibili.com/x/web-interface/popular/series/list")
                .await?;
            let arr = v["data"]["list"]
                .as_array()
                .ok_or_else(|| "每周必看列表为空".to_string())?;
            Ok(arr
                .iter()
                .map(|e| WeeklySeriesEntry {
                    number: e["number"].as_u64().unwrap_or(0) as u32,
                    subject: e["subject"].as_str().unwrap_or("").to_string(),
                    name: e["name"].as_str().unwrap_or("").to_string(),
                })
                .filter(|e| e.number > 0)
                .collect())
        })
    }

    /// Fetches videos for a specific weekly must-watch issue (`/x/web-interface/popular/series/one`).
    pub fn fetch_weekly_series_videos(&self, number: u32) -> Result<Vec<FeedVideo>, String> {
        self.rt.block_on(async move {
            let url = format!(
                "https://api.bilibili.com/x/web-interface/popular/series/one?number={number}"
            );
            let v = self.get_json(&url).await?;
            let arr = v["data"]["list"]
                .as_array()
                .ok_or_else(|| "该期每周必看暂无内容".to_string())?;
            let mut out = Vec::new();
            for item in arr {
                let bvid = item["bvid"].as_str().unwrap_or("").to_string();
                if bvid.is_empty() {
                    continue;
                }
                let pubdate = item["pubdate"].as_i64().unwrap_or(0);
                out.push(FeedVideo {
                    bvid,
                    aid: item["aid"].as_u64().unwrap_or(0),
                    cid: item["cid"].as_u64().unwrap_or(0),
                    title: item["title"].as_str().unwrap_or("").to_string(),
                    cover_url: normalize_https(item["pic"].as_str().unwrap_or("")),
                    up_name: item["owner"]["name"].as_str().unwrap_or("").to_string(),
                    up_mid: item["owner"]["mid"].as_u64().unwrap_or(0),
                    up_face: normalize_https(item["owner"]["face"].as_str().unwrap_or("")),
                    views: item["stat"]["view"].as_u64().unwrap_or(0),
                    danmaku_count: item["stat"]["danmaku"].as_u64().unwrap_or(0),
                    duration_sec: item["duration"].as_u64().unwrap_or(0),
                    pubdate,
                    pub_time_text: format_relative_time(pubdate),
                    badge: format!("第{number}期"),
                });
            }
            Ok(out)
        })
    }

    /// Fetches Bilibili video tags (`/x/tag/archive/tags`) for enhanced tag-based content filtering.
    #[allow(dead_code)]
    pub fn fetch_video_tags(&self, bvid: &str) -> Vec<String> {
        let bvid = bvid.to_string();
        self.rt.block_on(async move {
            let url = format!("https://api.bilibili.com/x/tag/archive/tags?bvid={bvid}");
            let Ok(v) = self.get_json(&url).await else {
                return Vec::new();
            };
            v["data"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|t| t["tag_name"].as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default()
        })
    }

    /// Fetches available official CC/AI subtitle tracks from `/x/player/wbi/v2`.
    pub fn fetch_subtitle_tracks(
        &self,
        bvid: &str,
        cid: u64,
    ) -> Result<Vec<BccSubtitleItem>, String> {
        let bvid = bvid.to_string();
        self.rt.block_on(async move {
            let params = [
                ("bvid".to_string(), bvid),
                ("cid".to_string(), cid.to_string()),
            ];
            let v = self
                .get_wbi_json("https://api.bilibili.com/x/player/wbi/v2", &params)
                .await?;
            let subs = v["data"]["subtitle"]["subtitles"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            Ok(subs
                .into_iter()
                .filter_map(|s| {
                    let url = normalize_https(s["subtitle_url"].as_str().unwrap_or(""));
                    if url.is_empty() {
                        return None;
                    }
                    Some(BccSubtitleItem {
                        id: s["id"].as_u64().unwrap_or(0),
                        lan: s["lan"].as_str().unwrap_or("zh").to_string(),
                        lan_doc: s["lan_doc"].as_str().unwrap_or("字幕").to_string(),
                        subtitle_url: url,
                    })
                })
                .collect())
        })
    }

    /// Downloads a BCC JSON subtitle and returns its raw JSON text.
    pub fn download_bcc_json(&self, url: &str) -> Result<String, String> {
        let normalized = normalize_https(url);
        self.rt.block_on(async move {
            let resp = self
                .http
                .get(&normalized)
                .header("User-Agent", crate::BILI_USER_AGENT)
                .header("Referer", crate::BILI_REFERER)
                .send()
                .await
                .map_err(|e| format!("下载字幕失败：{e}"))?;
            resp.text().await.map_err(|e| format!("读取字幕失败：{e}"))
        })
    }

    /// Fetches message center unread counters (`/x/msgfeed/unread`).
    pub fn fetch_msg_unread(&self) -> Result<MessageUnread, String> {
        if !self.is_logged_in_cached() {
            return Ok(MessageUnread::default());
        }
        self.rt.block_on(async {
            let v = self
                .get_json("https://api.bilibili.com/x/msgfeed/unread")
                .await?;
            let d = &v["data"];
            Ok(MessageUnread {
                reply: d["reply"].as_u64().unwrap_or(0) as u32,
                at: d["at"].as_u64().unwrap_or(0) as u32,
                like: d["like"].as_u64().unwrap_or(0) as u32,
                sys_msg: d["sys_msg"].as_u64().unwrap_or(0) as u32,
            })
        })
    }

    /// Fetches message center feed items (`kind`: `"reply"` / `"at"` / `"like"` / `"dm"`).
    pub fn fetch_messages(&self, kind: &str) -> Result<Vec<MessageItem>, String> {
        if !self.is_logged_in_cached() {
            return Err("请先扫码登录以查看消息中心".into());
        }
        let kind = kind.to_string();
        self.rt.block_on(async move {
            if kind == "dm" {
                let url = "https://api.vc.bilibili.com/session_svr/v1/session_svr/get_sessions?session_type=1&group_fold=1&unfollow_fold=0&sort_rule=2&size=25";
                let v = self.get_json(url).await?;
                let arr = v["data"]["session_list"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                return Ok(arr
                    .into_iter()
                    .map(|s| {
                        let talker_id = s["talker_id"].as_u64().unwrap_or(0);
                        let raw_content = s["last_msg"]["content"].as_str().unwrap_or("");
                        let preview = serde_json::from_str::<Value>(raw_content)
                            .ok()
                            .and_then(|j| j["content"].as_str().map(|t| t.to_string()))
                            .unwrap_or_else(|| raw_content.to_string());
                        let ts = s["last_msg"]["timestamp"].as_i64().unwrap_or(0);
                        let unread = s["unread_count"].as_u64().unwrap_or(0) as u32;
                        MessageItem {
                            id: talker_id,
                            sender: format!("用户 UID {talker_id}"),
                            title: if unread > 0 {
                                format!("未读 {unread} 条私信")
                            } else {
                                "私信会话".into()
                            },
                            preview,
                            time_text: format_relative_time(ts),
                            bvid: None,
                        }
                    })
                    .collect());
            }
            let endpoint = match kind.as_str() {
                "at" => "https://api.bilibili.com/x/msgfeed/at",
                "like" => "https://api.bilibili.com/x/msgfeed/like",
                _ => "https://api.bilibili.com/x/msgfeed/reply",
            };
            let v = self.get_json(endpoint).await?;
            let items = match kind.as_str() {
                "like" => v["data"]["total"]["items"].as_array().cloned(),
                _ => v["data"]["items"].as_array().cloned(),
            }
            .unwrap_or_default();

            Ok(items
                .into_iter()
                .map(|it| {
                    let id = it["id"].as_u64().unwrap_or(0);
                    let sender = if kind == "like" {
                        it["users"][0]["nickname"]
                            .as_str()
                            .unwrap_or("B站用户")
                            .to_string()
                    } else {
                        it["user"]["nickname"]
                            .as_str()
                            .unwrap_or("B站用户")
                            .to_string()
                    };
                    let title = it["item"]["title"].as_str().unwrap_or("").to_string();
                    let preview = if kind == "like" {
                        "赞了你的内容".to_string()
                    } else {
                        it["item"]["source_content"]
                            .as_str()
                            .or_else(|| it["item"]["target_reply_content"].as_str())
                            .unwrap_or("")
                            .to_string()
                    };
                    let ts = it["reply_time"]
                        .as_i64()
                        .or_else(|| it["at_time"].as_i64())
                        .or_else(|| it["like_time"].as_i64())
                        .unwrap_or(0);
                    let uri = it["item"]["uri"].as_str().unwrap_or("");
                    let bvid = extract_bvid(uri);
                    MessageItem {
                        id,
                        sender,
                        title,
                        preview,
                        time_text: format_relative_time(ts),
                        bvid,
                    }
                })
                .collect())
        })
    }

    /// Uploads raw ZIP bytes to a WebDAV endpoint reusing our pooled reqwest client.
    pub fn webdav_put(&self, url: &str, user: &str, pass: &str, body: Vec<u8>) -> Result<(), String> {
        let target = url.to_string();
        let user = user.to_string();
        let pass = pass.to_string();
        self.rt.block_on(async move {
            let mut req = self.http.put(&target).body(body).timeout(std::time::Duration::from_secs(20));
            if !user.is_empty() {
                req = req.basic_auth(user, Some(pass));
            }
            let resp = req.send().await.map_err(|e| format!("WebDAV 上传失败：{e}"))?;
            if !resp.status().is_success() {
                return Err(format!("WebDAV 服务器返回 HTTP {}", resp.status()));
            }
            Ok(())
        })
    }

    /// Downloads raw ZIP bytes from a WebDAV endpoint reusing our pooled reqwest client.
    pub fn webdav_get(&self, url: &str, user: &str, pass: &str) -> Result<Vec<u8>, String> {
        let target = url.to_string();
        let user = user.to_string();
        let pass = pass.to_string();
        self.rt.block_on(async move {
            let mut req = self.http.get(&target).timeout(std::time::Duration::from_secs(20));
            if !user.is_empty() {
                req = req.basic_auth(user, Some(pass));
            }
            let resp = req.send().await.map_err(|e| format!("WebDAV 下载失败：{e}"))?;
            if !resp.status().is_success() {
                return Err(format!("WebDAV 服务器返回 HTTP {}", resp.status()));
            }
            let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
            Ok(bytes.to_vec())
        })
    }
}

/// Converts Bilibili BCC subtitle JSON (`body: [{from, to, content}]`) to standard SRT format.
pub fn bcc_json_to_srt(bcc_json: &str) -> Result<String, String> {
    let v: Value = serde_json::from_str(bcc_json).map_err(|e| format!("解析 BCC JSON 失败：{e}"))?;
    let body = v["body"]
        .as_array()
        .ok_or_else(|| "BCC 字幕缺少 body 数组".to_string())?;
    let mut out = String::new();
    for (i, row) in body.iter().enumerate() {
        let from = row["from"].as_f64().unwrap_or(0.0);
        let to = row["to"].as_f64().unwrap_or(from + 1.5);
        let content = row["content"].as_str().unwrap_or("").trim();
        if content.is_empty() {
            continue;
        }
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            i + 1,
            fmt_srt_time(from),
            fmt_srt_time(to),
            content
        ));
    }
    Ok(out)
}

/// Converts Bilibili BCC subtitle JSON to standard WebVTT format.
pub fn bcc_json_to_vtt(bcc_json: &str) -> Result<String, String> {
    let v: Value = serde_json::from_str(bcc_json).map_err(|e| format!("解析 BCC JSON 失败：{e}"))?;
    let body = v["body"]
        .as_array()
        .ok_or_else(|| "BCC 字幕缺少 body 数组".to_string())?;
    let mut out = String::from("WEBVTT\n\n");
    for row in body {
        let from = row["from"].as_f64().unwrap_or(0.0);
        let to = row["to"].as_f64().unwrap_or(from + 1.5);
        let content = row["content"].as_str().unwrap_or("").trim();
        if content.is_empty() {
            continue;
        }
        out.push_str(&format!(
            "{} --> {}\n{}\n\n",
            fmt_vtt_time(from),
            fmt_vtt_time(to),
            content
        ));
    }
    Ok(out)
}

fn fmt_srt_time(sec: f64) -> String {
    let ms = (sec.max(0.0) * 1000.0).round() as u64;
    let h = ms / 3_600_000;
    let m = (ms % 3_600_000) / 60_000;
    let s = (ms % 60_000) / 1000;
    let rem = ms % 1000;
    format!("{h:02}:{m:02}:{s:02},{rem:03}")
}

fn fmt_vtt_time(sec: f64) -> String {
    fmt_srt_time(sec).replace(',', ".")
}
