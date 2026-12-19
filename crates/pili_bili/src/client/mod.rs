mod actions;
mod m4;
mod m5;

pub use m5::{bcc_json_to_srt, bcc_json_to_vtt};

use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flate2::read::{DeflateDecoder, GzDecoder, ZlibDecoder};
use parking_lot::Mutex;
use qrcode::{Color, QrCode};
use reqwest::header::{HeaderMap, HeaderValue, COOKIE, ORIGIN, REFERER, USER_AGENT};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::*;
use crate::wbi::{extract_key_from_url, get_mixin_key, sign_wbi_query};

pub const BILI_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
pub const BILI_REFERER: &str = "https://www.bilibili.com/";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PersistedSession {
    cookies: HashMap<String, String>,
}

struct SessionState {
    cookies: HashMap<String, String>,
    mixin_key: Option<(String, Instant)>,
    spi_ready: bool,
}

pub struct BiliClient {
    http: reqwest::Client,
    raw_http: reqwest::Client,
    rt: tokio::runtime::Runtime,
    state: Arc<Mutex<SessionState>>,
    session_path: PathBuf,
}

impl BiliClient {
    pub fn new() -> Result<Self, String> {
        let mut default_headers = HeaderMap::new();
        default_headers.insert(USER_AGENT, HeaderValue::from_static(BILI_USER_AGENT));
        default_headers.insert(REFERER, HeaderValue::from_static(BILI_REFERER));
        default_headers.insert(ORIGIN, HeaderValue::from_static("https://www.bilibili.com"));

        let http = reqwest::Client::builder()
            .default_headers(default_headers.clone())
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| format!("reqwest init failed: {e}"))?;

        let raw_http = reqwest::Client::builder()
            .default_headers(default_headers)
            .no_deflate()
            .no_gzip()
            .no_brotli()
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| format!("reqwest raw init failed: {e}"))?;

        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(3)
            .enable_all()
            .thread_name("pili-bili-rt")
            .build()
            .map_err(|e| format!("tokio rt failed: {e}"))?;

        let session_path = session_file_path();
        let cookies = load_persisted_cookies(&session_path);

        Ok(Self {
            http,
            raw_http,
            rt,
            state: Arc::new(Mutex::new(SessionState {
                cookies,
                mixin_key: None,
                spi_ready: false,
            })),
            session_path,
        })
    }

    pub fn cookie_header(&self) -> String {
        let s = self.state.lock();
        s.cookies
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; ")
    }

    pub fn is_logged_in_cached(&self) -> bool {
        self.state.lock().cookies.contains_key("SESSDATA")
    }

    pub fn buvid3(&self) -> Option<String> {
        self.state.lock().cookies.get("buvid3").cloned()
    }

    fn csrf_token(&self) -> Result<String, String> {
        self.state
            .lock()
            .cookies
            .get("bili_jct")
            .filter(|s| !s.is_empty())
            .cloned()
            .ok_or_else(|| "请先点击左侧头像扫码登录 B 站账号".to_string())
    }

    fn current_uid(&self) -> u64 {
        self.state
            .lock()
            .cookies
            .get("DedeUserID")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0)
    }

    async fn post_form(&self, url: &str, params: &[(&str, String)]) -> Result<Value, String> {
        self.ensure_spi_buvid().await;
        let cookie = self.cookie_header();
        let mut req = self.http.post(url).form(params);
        if !cookie.is_empty() {
            req = req.header(COOKIE, cookie);
        }
        let resp = req.send().await.map_err(|e| format!("请求失败: {e}"))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(format!("HTTP 错误 {}", status.as_u16()));
        }
        resp.json::<Value>()
            .await
            .map_err(|e| format!("JSON 解析失败: {e}"))
    }

    fn save_cookies(&self) {
        let cookies = self.state.lock().cookies.clone();
        if let Some(parent) = self.session_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&PersistedSession { cookies }) {
            let _ = std::fs::write(&self.session_path, json);
        }
    }

    pub fn logout(&self) {
        {
            let mut s = self.state.lock();
            s.cookies.remove("SESSDATA");
            s.cookies.remove("bili_jct");
            s.cookies.remove("DedeUserID");
            s.cookies.remove("DedeUserID__ckMd5");
            s.mixin_key = None;
        }
        self.save_cookies();
    }

    async fn ensure_spi_buvid(&self) {
        {
            let s = self.state.lock();
            if s.spi_ready || (s.cookies.contains_key("buvid3") && s.cookies.contains_key("buvid4"))
            {
                return;
            }
        }
        if let Ok(resp) = self
            .http
            .get("https://api.bilibili.com/x/frontend/finger/spi")
            .send()
            .await
        {
            if let Ok(v) = resp.json::<Value>().await {
                if v["code"].as_i64() == Some(0) {
                    let mut s = self.state.lock();
                    if let Some(b3) = v["data"]["b_3"].as_str() {
                        s.cookies.insert("buvid3".into(), b3.to_string());
                    }
                    if let Some(b4) = v["data"]["b_4"].as_str() {
                        s.cookies.insert("buvid4".into(), b4.to_string());
                    }
                    s.spi_ready = true;
                }
            }
        }
        self.save_cookies();
    }

    async fn get_json(&self, url: &str) -> Result<Value, String> {
        self.ensure_spi_buvid().await;
        let cookie = self.cookie_header();
        let mut req = self.http.get(url);
        if !cookie.is_empty() {
            req = req.header(COOKIE, cookie);
        }
        let resp = req.send().await.map_err(|e| format!("网络请求失败: {e}"))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(format!("HTTP 错误 {}", status.as_u16()));
        }
        resp.json::<Value>()
            .await
            .map_err(|e| format!("JSON 解析失败: {e}"))
    }

    async fn ensure_mixin_key(&self) -> Result<String, String> {
        {
            let s = self.state.lock();
            if let Some((key, at)) = &s.mixin_key {
                if at.elapsed() < Duration::from_secs(3600 * 6) && !key.is_empty() {
                    return Ok(key.clone());
                }
            }
        }
        let v = self
            .get_json("https://api.bilibili.com/x/web-interface/nav")
            .await?;
        let img_url = v["data"]["wbi_img"]["img_url"].as_str().unwrap_or("");
        let sub_url = v["data"]["wbi_img"]["sub_url"].as_str().unwrap_or("");
        if img_url.is_empty() || sub_url.is_empty() {
            return Err("无法获取 WBI 签名密钥".into());
        }
        let key = get_mixin_key(
            &extract_key_from_url(img_url),
            &extract_key_from_url(sub_url),
        );
        self.state.lock().mixin_key = Some((key.clone(), Instant::now()));
        Ok(key)
    }

    async fn get_wbi_json(&self, base_url: &str, params: &[(String, String)]) -> Result<Value, String> {
        let key = self.ensure_mixin_key().await?;
        let qs = sign_wbi_query(params, &key);
        let full = format!("{base_url}?{qs}");
        self.get_json(&full).await
    }

    // ========================================================================
    // Auth: Profile & Web QR Code Login
    // ========================================================================

    pub fn fetch_user_profile(&self) -> Result<UserProfile, String> {
        self.rt.block_on(async {
            let v = self
                .get_json("https://api.bilibili.com/x/web-interface/nav")
                .await?;
            let data = &v["data"];
            // Cache WBI keys opportunistic
            if let (Some(iu), Some(su)) = (
                data["wbi_img"]["img_url"].as_str(),
                data["wbi_img"]["sub_url"].as_str(),
            ) {
                let key = get_mixin_key(&extract_key_from_url(iu), &extract_key_from_url(su));
                if !key.is_empty() {
                    self.state.lock().mixin_key = Some((key, Instant::now()));
                }
            }
            let is_login = data["isLogin"].as_bool().unwrap_or(false);
            Ok(UserProfile {
                is_login,
                mid: data["mid"].as_u64().unwrap_or(0),
                uname: data["uname"].as_str().unwrap_or("").to_string(),
                face: normalize_https(data["face"].as_str().unwrap_or("")),
                level: data["level_info"]["current_level"].as_u64().unwrap_or(0) as u8,
                vip_status: data["vipStatus"].as_i64().unwrap_or(0) as i32,
                coins: data["money"].as_f64().unwrap_or(0.0),
            })
        })
    }

    pub fn generate_qr(&self) -> Result<QrSession, String> {
        self.rt.block_on(async {
            let v = self
                .get_json("https://passport.bilibili.com/x/passport-login/web/qrcode/generate")
                .await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("生成二维码失败").to_string());
            }
            let url = v["data"]["url"]
                .as_str()
                .ok_or("missing qr url")?
                .to_string();
            let qrcode_key = v["data"]["qrcode_key"]
                .as_str()
                .ok_or("missing qrcode_key")?
                .to_string();

            let code = QrCode::new(url.as_bytes()).map_err(|e| format!("QR encode error: {e}"))?;
            let matrix_size = code.width();
            let mut modules = Vec::with_capacity(matrix_size * matrix_size);
            for y in 0..matrix_size {
                for x in 0..matrix_size {
                    modules.push(code[(x, y)] == Color::Dark);
                }
            }

            Ok(QrSession {
                url,
                qrcode_key,
                matrix_size,
                modules,
            })
        })
    }

    pub fn poll_qr(&self, qrcode_key: &str) -> QrPollState {
        self.rt.block_on(async {
            let url = format!(
                "https://passport.bilibili.com/x/passport-login/web/qrcode/poll?qrcode_key={}",
                qrcode_key
            );
            let resp = match self.http.get(&url).send().await {
                Ok(r) => r,
                Err(e) => return QrPollState::Error(format!("轮询失败: {e}")),
            };
            // Capture Set-Cookie headers
            let mut set_cookies: Vec<(String, String)> = Vec::new();
            for val in resp.headers().get_all(reqwest::header::SET_COOKIE) {
                if let Ok(s) = val.to_str() {
                    if let Some(first) = s.split(';').next() {
                        if let Some((k, v)) = first.split_once('=') {
                            set_cookies.push((k.trim().to_string(), v.trim().to_string()));
                        }
                    }
                }
            }
            let v = match resp.json::<Value>().await {
                Ok(j) => j,
                Err(e) => return QrPollState::Error(format!("解析失败: {e}")),
            };
            let code = v["data"]["code"].as_i64().unwrap_or(-1);
            match code {
                86101 => QrPollState::WaitingScan,
                86090 => QrPollState::ScannedWaitConfirm,
                86038 => QrPollState::Expired,
                0 => {
                    {
                        let mut st = self.state.lock();
                        for (k, val) in set_cookies {
                            if !k.is_empty() && !val.is_empty() {
                                st.cookies.insert(k, val);
                            }
                        }
                        // Also extract cookies from redirect URL query params if present
                        if let Some(cb_url) = v["data"]["url"].as_str() {
                            if let Ok(parsed) = url::Url::parse(cb_url) {
                                for (k, val) in parsed.query_pairs() {
                                    if matches!(
                                        k.as_ref(),
                                        "DedeUserID" | "DedeUserID__ckMd5" | "SESSDATA" | "bili_jct"
                                    ) {
                                        st.cookies.insert(k.into_owned(), val.into_owned());
                                    }
                                }
                            }
                        }
                        st.mixin_key = None;
                    }
                    self.save_cookies();
                    QrPollState::Success
                }
                _ => QrPollState::Error(
                    v["data"]["message"]
                        .as_str()
                        .unwrap_or("未知状态")
                        .to_string(),
                ),
            }
        })
    }

    // ========================================================================
    // Feeds, Popular & Search
    // ========================================================================

    pub fn fetch_home_feed(&self, fresh_idx: u32) -> Result<Vec<FeedVideo>, String> {
        self.rt.block_on(async {
            let v = self
                .get_wbi_json(
                    "https://api.bilibili.com/x/web-interface/wbi/index/top/feed/rcmd",
                    &[
                        ("ps".into(), "16".into()),
                        ("fresh_type".into(), "4".into()),
                        ("fresh_idx".into(), fresh_idx.to_string()),
                        ("fresh_idx_1h".into(), fresh_idx.to_string()),
                        ("feed_version".into(), "V8".into()),
                    ],
                )
                .await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("获取推荐流失败").to_string());
            }
            let mut out = Vec::new();
            if let Some(items) = v["data"]["item"].as_array() {
                for item in items {
                    let bvid = item["bvid"].as_str().unwrap_or("");
                    if bvid.is_empty() {
                        continue;
                    }
                    let title = item["title"].as_str().unwrap_or("").to_string();
                    if title.is_empty() {
                        continue;
                    }
                    let cover = normalize_https(item["pic"].as_str().unwrap_or(""));
                    let up_name = item["owner"]["name"].as_str().unwrap_or("UP主").to_string();
                    let up_mid = item["owner"]["mid"].as_u64().unwrap_or(0);
                    let up_face = normalize_https(item["owner"]["face"].as_str().unwrap_or(""));
                    let views = item["stat"]["view"].as_u64().unwrap_or(0);
                    let danmaku = item["stat"]["danmaku"].as_u64().unwrap_or(0);
                    let duration = item["duration"].as_u64().unwrap_or(0);
                    let aid = item["id"].as_u64().unwrap_or(0);
                    let cid = item["cid"].as_u64().unwrap_or(0);
                    let pubdate = item["pubdate"].as_i64().unwrap_or(0);
                    let badge = if item["rcmd_reason"]["content"].as_str().unwrap_or("").contains("万")
                    {
                        "热门".to_string()
                    } else {
                        "HD".to_string()
                    };
                    out.push(FeedVideo {
                        bvid: bvid.to_string(),
                        aid,
                        cid,
                        title,
                        cover_url: cover,
                        up_name,
                        up_mid,
                        up_face,
                        views,
                        danmaku_count: danmaku,
                        duration_sec: duration,
                        pubdate,
                        pub_time_text: String::new(),
                        badge,
                    });
                }
            }
            Ok(out)
        })
    }

    pub fn fetch_popular(&self, page: u32) -> Result<Vec<FeedVideo>, String> {
        self.rt.block_on(async {
            let url = format!(
                "https://api.bilibili.com/x/web-interface/popular?ps=16&pn={}",
                page.max(1)
            );
            let v = self.get_json(&url).await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("获取热门失败").to_string());
            }
            let mut out = Vec::new();
            if let Some(items) = v["data"]["list"].as_array() {
                for item in items {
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
                        badge: item["rcmd_reason"]["content"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .unwrap_or("热门")
                            .to_string(),
                    });
                }
            }
            Ok(out)
        })
    }

    pub fn search_videos(&self, keyword: &str) -> Result<Vec<FeedVideo>, String> {
        self.rt.block_on(async {
            let v = self
                .get_wbi_json(
                    "https://api.bilibili.com/x/web-interface/wbi/search/type",
                    &[
                        ("search_type".into(), "video".into()),
                        ("keyword".into(), keyword.to_string()),
                        ("page".into(), "1".into()),
                        ("page_size".into(), "20".into()),
                    ],
                )
                .await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("搜索失败").to_string());
            }
            let mut out = Vec::new();
            if let Some(items) = v["data"]["result"].as_array() {
                for item in items {
                    let bvid = item["bvid"].as_str().unwrap_or("");
                    if bvid.is_empty() {
                        continue;
                    }
                    let raw_title = item["title"].as_str().unwrap_or("");
                    let title = strip_html_tags(raw_title);
                    let dur_str = item["duration"].as_str().unwrap_or("0:00");
                    out.push(FeedVideo {
                        bvid: bvid.to_string(),
                        aid: item["aid"].as_u64().unwrap_or(0),
                        cid: 0,
                        title,
                        cover_url: normalize_https(item["pic"].as_str().unwrap_or("")),
                        up_name: item["author"].as_str().unwrap_or("UP主").to_string(),
                        up_mid: item["mid"].as_u64().unwrap_or(0),
                        up_face: normalize_https(item["upic"].as_str().unwrap_or("")),
                        views: item["play"].as_u64().unwrap_or(0),
                        danmaku_count: item["video_review"].as_u64().unwrap_or(0),
                        duration_sec: parse_duration_str(dur_str),
                        pubdate: item["pubdate"].as_i64().unwrap_or(0),
                        pub_time_text: String::new(),
                        badge: "搜索".into(),
                    });
                }
            }
            Ok(out)
        })
    }

    // ========================================================================
    // Video Detail, 4K DASH PlayURL (with voice_balance=1), Related, Comments
    // ========================================================================

    pub fn fetch_video_detail(&self, bvid: &str) -> Result<VideoDetail, String> {
        self.rt.block_on(async {
            let url = format!("https://api.bilibili.com/x/web-interface/view?bvid={bvid}");
            let v = self.get_json(&url).await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("获取视频详情失败").to_string());
            }
            let d = &v["data"];
            let mut pages = Vec::new();
            if let Some(arr) = d["pages"].as_array() {
                for (idx, p) in arr.iter().enumerate() {
                    pages.push(VideoPage {
                        index: idx,
                        cid: p["cid"].as_u64().unwrap_or(0),
                        part_title: p["part"].as_str().unwrap_or("正片").to_string(),
                        duration_sec: p["duration"].as_u64().unwrap_or(0),
                    });
                }
            }
            let first_cid = d["cid"]
                .as_u64()
                .or_else(|| pages.first().map(|p| p.cid))
                .unwrap_or(0);
            Ok(VideoDetail {
                bvid: d["bvid"].as_str().unwrap_or(bvid).to_string(),
                aid: d["aid"].as_u64().unwrap_or(0),
                cid: first_cid,
                title: d["title"].as_str().unwrap_or("").to_string(),
                desc: d["desc"].as_str().unwrap_or("").to_string(),
                cover_url: normalize_https(d["pic"].as_str().unwrap_or("")),
                up_name: d["owner"]["name"].as_str().unwrap_or("UP主").to_string(),
                up_mid: d["owner"]["mid"].as_u64().unwrap_or(0),
                up_face: normalize_https(d["owner"]["face"].as_str().unwrap_or("")),
                views: d["stat"]["view"].as_u64().unwrap_or(0),
                danmaku_count: d["stat"]["danmaku"].as_u64().unwrap_or(0),
                likes: d["stat"]["like"].as_u64().unwrap_or(0),
                coins: d["stat"]["coin"].as_u64().unwrap_or(0),
                favorites: d["stat"]["favorite"].as_u64().unwrap_or(0),
                shares: d["stat"]["share"].as_u64().unwrap_or(0),
                pubdate: d["pubdate"].as_i64().unwrap_or(0),
                pages,
            })
        })
    }

    pub fn fetch_playurl(&self, bvid: &str, cid: u64, qn: u32) -> Result<PlayUrlData, String> {
        self.rt.block_on(async {
            let mut params = vec![
                ("bvid".into(), bvid.to_string()),
                ("cid".into(), cid.to_string()),
                ("qn".into(), qn.to_string()),
                ("fnval".into(), "4048".into()),
                ("fourk".into(), "1".into()),
                ("fnver".into(), "0".into()),
                ("voice_balance".into(), "1".into()),
                ("gaia_source".into(), "pre-load".into()),
                ("web_location".into(), "1315873".into()),
            ];
            if !self.is_logged_in_cached() {
                params.push(("try_look".into(), "1".into()));
            }
            let v = self
                .get_wbi_json("https://api.bilibili.com/x/player/wbi/playurl", &params)
                .await?;
            if v["code"].as_i64() != Some(0) {
                return Err(v["message"].as_str().unwrap_or("获取播放地址失败").to_string());
            }
            let d = &v["data"];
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
                        fps: item["frameRate"].as_str().unwrap_or("30").to_string(),
                        urls,
                    });
                }
            }
            // Sort highest quality first, preferring HEVC/AV1 over AVC at same id
            videos.sort_by(|a, b| {
                b.id.cmp(&a.id)
                    .then_with(|| codec_rank(&b.codec).cmp(&codec_rank(&a.codec)))
                    .then_with(|| b.bandwidth.cmp(&a.bandwidth))
            });

            let mut audios = Vec::new();
            // Include Hi-Res / Dolby if available, then standard dash audio
            if let Some(flac_audio) = d["dash"]["flac"]["audio"].as_object() {
                let item = Value::Object(flac_audio.clone());
                let urls = collect_urls(&item);
                if !urls.is_empty() {
                    audios.push(DashStream {
                        id: item["id"].as_u64().unwrap_or(30251) as u32,
                        label: "Hi-Res 无损".into(),
                        codec: "FLAC".into(),
                        bandwidth: item["bandwidth"].as_u64().unwrap_or(0),
                        width: 0,
                        height: 0,
                        fps: String::new(),
                        urls,
                    });
                }
            }
            if let Some(arr) = d["dash"]["audio"].as_array() {
                for item in arr {
                    let urls = collect_urls(item);
                    if urls.is_empty() {
                        continue;
                    }
                    let id = item["id"].as_u64().unwrap_or(30280) as u32;
                    audios.push(DashStream {
                        id,
                        label: format!("{}k AAC", item["bandwidth"].as_u64().unwrap_or(128000) / 1000),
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
                if let Some(first) = arr.first() {
                    if let Some(u) = first["url"].as_str() {
                        durl_fallback.push(u.to_string());
                    }
                }
            }

            let volume = d["volume"].as_object().map(|vo| VolumeMeta {
                measured_i: vo.get("measured_i").and_then(|x| x.as_f64()).unwrap_or(0.0),
                measured_lra: vo.get("measured_lra").and_then(|x| x.as_f64()).unwrap_or(0.0),
                measured_tp: vo.get("measured_tp").and_then(|x| x.as_f64()).unwrap_or(0.0),
                measured_threshold: vo
                    .get("measured_threshold")
                    .and_then(|x| x.as_f64())
                    .unwrap_or(0.0),
                target_offset: vo.get("target_offset").and_then(|x| x.as_f64()).unwrap_or(0.0),
                target_i: vo.get("target_i").and_then(|x| x.as_f64()).unwrap_or(-16.0),
                target_tp: vo.get("target_tp").and_then(|x| x.as_f64()).unwrap_or(-1.5),
            });

            Ok(PlayUrlData {
                quality,
                videos,
                audios,
                durl_fallback,
                volume,
            })
        })
    }

    pub fn fetch_related(&self, bvid: &str) -> Result<Vec<FeedVideo>, String> {
        self.rt.block_on(async {
            let url = format!("https://api.bilibili.com/x/web-interface/archive/related?bvid={bvid}");
            let v = self.get_json(&url).await?;
            let mut out = Vec::new();
            if let Some(arr) = v["data"].as_array() {
                for item in arr.iter().take(12) {
                    let bv = item["bvid"].as_str().unwrap_or("");
                    if bv.is_empty() {
                        continue;
                    }
                    out.push(FeedVideo {
                        bvid: bv.to_string(),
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
                        badge: "推荐".into(),
                    });
                }
            }
            Ok(out)
        })
    }

    pub fn fetch_comments(&self, aid: u64) -> Result<Vec<CommentEntry>, String> {
        self.rt.block_on(async {
            let v = match self
                .get_wbi_json(
                    "https://api.bilibili.com/x/v2/reply/wbi/main",
                    &[
                        ("oid".into(), aid.to_string()),
                        ("type".into(), "1".into()),
                        ("mode".into(), "3".into()),
                        ("plat".into(), "1".into()),
                        ("seek_rpid".into(), String::new()),
                        ("web_location".into(), "1315875".into()),
                    ],
                )
                .await
            {
                Ok(j) if j["code"].as_i64() == Some(0) => j,
                _ => {
                    let url = format!(
                        "https://api.bilibili.com/x/v2/reply?oid={aid}&type=1&sort=2&ps=20&pn=1"
                    );
                    self.get_json(&url).await?
                }
            };
            let mut out = Vec::new();
            // Include pinned top_replies first if present, then main replies
            for arr_key in ["top_replies", "replies"] {
                if let Some(arr) = v["data"][arr_key].as_array() {
                    for r in arr {
                        let content = r["content"]["message"].as_str().unwrap_or("").trim();
                        if content.is_empty() {
                            continue;
                        }
                        out.push(CommentEntry {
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
                        });
                    }
                }
            }
            Ok(out)
        })
    }

    /// Fetches real Bilibili XML danmaku for `cid` and computes the high-energy density curve via `pili_core`.
    pub fn fetch_danmaku(
        &self,
        cid: u64,
        duration_sec: u64,
    ) -> Result<(Vec<DanmakuEntry>, Vec<f32>), String> {
        self.rt.block_on(async {
            let url = format!("https://comment.bilibili.com/{cid}.xml");
            let resp = self
                .raw_http
                .get(&url)
                .send()
                .await
                .map_err(|e| format!("拉取弹幕失败: {e}"))?;
            let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
            let xml = decode_maybe_compressed(&bytes);
            let mut list = parse_danmaku_xml(&xml);
            list.sort_by(|a, b| a.time_sec.total_cmp(&b.time_sec));

            let dur_ms = (duration_sec.max(30) * 1000) as i32;
            let progress: Vec<i32> = list.iter().map(|d| (d.time_sec * 1000.0) as i32).collect();
            let lens: Vec<u32> = list.iter().map(|d| d.text.chars().count() as u32).collect();
            let sizes: Vec<i32> = list.iter().map(|d| d.font_size as i32).collect();

            let curve = if !list.is_empty() {
                pili_core::danmaku_merge::compute_density_trend(&progress, &lens, &sizes, dur_ms)
                    .map(|v| v.into_iter().map(|x| x as f32).collect())
                    .unwrap_or_default()
            } else {
                Vec::new()
            };

            Ok((list, curve))
        })
    }

    /// Downloads a Bilibili cover or avatar image and decodes straight to BGRA8 pixels for GPUI RenderImage.
    /// Automatically falls back to the raw unsuffixed URL if CDN thumbnail resize fails (fixes missing UP avatars!).
    pub fn fetch_image_bgra(&self, url: &str, suffix: Option<&str>) -> Result<(u32, u32, Vec<u8>), String> {
        let raw = normalize_https(url);
        if raw.is_empty() {
            return Err("empty image url".into());
        }
        let mut candidates = Vec::with_capacity(2);
        if let Some(suf) = suffix {
            let lower = raw.to_ascii_lowercase();
            let can_suffix = !raw.contains('@')
                && !raw.contains('?')
                && !lower.ends_with(".gif")
                && !lower.contains("noface")
                && (lower.contains("hdslb.com") || lower.contains("bilibili.com"));
            if can_suffix {
                candidates.push(format!("{raw}{suf}"));
            }
        }
        candidates.push(raw);

        self.rt.block_on(async {
            let mut last_err = String::new();
            for candidate in &candidates {
                for _ in 0..2 {
                    match self.http.get(candidate).send().await {
                        Ok(resp) if resp.status().is_success() => match resp.bytes().await {
                            Ok(bytes) => match image::load_from_memory(&bytes) {
                                Ok(dyn_img) => {
                                    let img = dyn_img.into_rgba8();
                                    let (w, h) = img.dimensions();
                                    let mut bgra = img.into_raw();
                                    for px in bgra.chunks_exact_mut(4) {
                                        px.swap(0, 2);
                                    }
                                    return Ok((w, h, bgra));
                                }
                                Err(e) => {
                                    last_err = format!("decode image failed: {e}");
                                    break; // Try next candidate (e.g. unsuffixed raw URL)
                                }
                            },
                            Err(e) => last_err = e.to_string(),
                        },
                        Ok(resp) => {
                            last_err = format!("HTTP {}", resp.status().as_u16());
                            break; // Immediately fall back to raw URL on 404/403
                        }
                        Err(e) => last_err = e.to_string(),
                    }
                }
            }
            Err(last_err)
        })
    }
}

fn session_file_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let portable_data = dir.join("data");
            if portable_data.is_dir() || dir.join(".portable").exists() {
                let _ = std::fs::create_dir_all(&portable_data);
                return portable_data.join("session.json");
            }
        }
    }
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let new_path = base.join("BiliPaw").join("session.json");
    if !new_path.exists() {
        let legacy = base.join("PiliNara-GPUI").join("session.json");
        if legacy.exists() {
            if let Some(parent) = new_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::copy(&legacy, &new_path);
        }
    }
    new_path
}

fn load_persisted_cookies(path: &PathBuf) -> HashMap<String, String> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<PersistedSession>(&s).ok())
        .map(|p| p.cookies)
        .unwrap_or_default()
}

pub(super) fn normalize_https(url: &str) -> String {
    let s = url.trim();
    if s.is_empty() {
        String::new()
    } else if s.starts_with("https://") {
        s.to_string()
    } else if s.starts_with("//") {
        format!("https:{s}")
    } else if let Some(rest) = s.strip_prefix("http://") {
        format!("https://{rest}")
    } else if s.contains('.') && !s.starts_with('/') {
        format!("https://{s}")
    } else {
        s.to_string()
    }
}

fn collect_urls(item: &Value) -> Vec<String> {
    let mut urls = Vec::new();
    for key in ["baseUrl", "base_url"] {
        if let Some(u) = item[key].as_str() {
            if !u.is_empty() && !urls.iter().any(|x| x == u) {
                urls.push(u.to_string());
            }
        }
    }
    for key in ["backupUrl", "backup_url"] {
        if let Some(arr) = item[key].as_array() {
            for v in arr {
                if let Some(u) = v.as_str() {
                    if !u.is_empty() && !urls.iter().any(|x| x == u) {
                        urls.push(u.to_string());
                    }
                }
            }
        }
    }
    // Deprioritize slow PCDN nodes (*.mcdn.bilivideo.cn / szbdyd.com) and prioritize fast official UPOS mirrors!
    urls.sort_by_key(|u| cdn_url_priority(u));
    urls
}

fn cdn_url_priority(url: &str) -> u8 {
    let lower = url.to_ascii_lowercase();
    if lower.contains("mcdn.bilivideo")
        || lower.contains("szbdyd.com")
        || lower.contains("pcdn")
        || lower.contains("bilivideo.net")
    {
        return 9;
    }
    if lower.contains("upos-sz-mirrorcos")
        || lower.contains("upos-sz-mirrorali")
        || lower.contains("upos-sz-mirrorhw")
    {
        return 0;
    }
    if lower.contains("upos-") {
        return 1;
    }
    3
}

fn codec_rank(codec: &str) -> u8 {
    match codec {
        "HEVC" => 3,
        "AV1" => 2,
        _ => 1,
    }
}

fn strip_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

pub(super) fn parse_duration_str(s: &str) -> u64 {
    let parts: Vec<u64> = s
        .split(':')
        .filter_map(|p| p.trim().parse::<u64>().ok())
        .collect();
    match parts.as_slice() {
        [m, s] => m * 60 + s,
        [h, m, s] => h * 3600 + m * 60 + s,
        _ => 0,
    }
}

pub(super) fn parse_cn_count(s: &str) -> u64 {
    let t = s.trim();
    if let Some(num) = t.strip_suffix('万') {
        return (num.parse::<f64>().unwrap_or(0.0) * 10_000.0) as u64;
    }
    if let Some(num) = t.strip_suffix('亿') {
        return (num.parse::<f64>().unwrap_or(0.0) * 100_000_000.0) as u64;
    }
    t.parse::<u64>().unwrap_or(0)
}

fn decode_maybe_compressed(bytes: &[u8]) -> String {
    if bytes.starts_with(b"<?xml") || bytes.starts_with(b"<i>") {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    // Try raw deflate first (Bilibili comment.bilibili.com default)
    let mut out = String::new();
    if DeflateDecoder::new(bytes).read_to_string(&mut out).is_ok() && out.contains("<d ") {
        return out;
    }
    out.clear();
    if ZlibDecoder::new(bytes).read_to_string(&mut out).is_ok() && out.contains("<d ") {
        return out;
    }
    out.clear();
    if GzDecoder::new(bytes).read_to_string(&mut out).is_ok() && out.contains("<d ") {
        return out;
    }
    String::from_utf8_lossy(bytes).into_owned()
}

fn parse_danmaku_xml(xml: &str) -> Vec<DanmakuEntry> {
    let mut out = Vec::new();
    let mut cursor = xml;
    while let Some(pos) = cursor.find("<d p=\"") {
        let rest = &cursor[pos + 6..];
        let Some(end_p) = rest.find("\">") else {
            break;
        };
        let p_attr = &rest[..end_p];
        let after_p = &rest[end_p + 2..];
        let Some(end_d) = after_p.find("</d>") else {
            break;
        };
        let text = strip_html_tags(&after_p[..end_d]).trim().to_string();
        cursor = &after_p[end_d + 4..];

        if text.is_empty() {
            continue;
        }
        let cols: Vec<&str> = p_attr.split(',').collect();
        if cols.len() >= 4 {
            let time_sec = cols[0].parse::<f64>().unwrap_or(0.0);
            let mode = cols[1].parse::<u8>().unwrap_or(1);
            let font_size = cols[2].parse::<u16>().unwrap_or(25);
            let color_rgb = cols[3].parse::<u32>().unwrap_or(0xFFFFFF);
            out.push(DanmakuEntry {
                time_sec,
                mode,
                font_size,
                color_rgb,
                text,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_danmaku_xml() {
        let xml = r#"<i><d p="12.5,1,25,16777215,1700000000,0,abc,1">前方高能！</d><d p="30.2,5,25,16711680,1700000001,0,def,2">4K太清晰了</d></i>"#;
        let list = parse_danmaku_xml(xml);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].text, "前方高能！");
        assert!((list[0].time_sec - 12.5).abs() < 0.01);
        assert_eq!(list[1].color_rgb, 0xFF0000);
    }

    #[test]
    #[ignore]
    fn test_live_bilibili_pipeline() {
        let client = BiliClient::new().expect("client init");
        let qr = client.generate_qr().expect("qr generate");
        println!("QR ok: size={}x{} key_len={}", qr.matrix_size, qr.matrix_size, qr.qrcode_key.len());
        assert!(qr.matrix_size >= 21);

        let feed = client.fetch_home_feed(1).expect("home feed");
        println!("Home feed ok: {} items, first={} ({})", feed.len(), feed[0].title, feed[0].bvid);
        assert!(!feed.is_empty());

        let first = &feed[0];
        let (w, h, bgra) = client
            .fetch_image_bgra(&first.cover_url, Some("@672w_420h_1c.webp"))
            .expect("cover decode");
        println!("Cover decode ok: {}x{} ({} bytes)", w, h, bgra.len());
        assert!(w > 0 && h > 0);

        let detail = client.fetch_video_detail(&first.bvid).expect("detail");
        println!("Detail ok: aid={} cid={} pages={}", detail.aid, detail.cid, detail.pages.len());

        let play = client.fetch_playurl(&detail.bvid, detail.cid, 120).expect("playurl");
        println!(
            "PlayURL ok: qn={} videos={} audios={} has_vol={}",
            play.quality,
            play.videos.len(),
            play.audios.len(),
            play.volume.as_ref().map(|v| v.is_valid()).unwrap_or(false)
        );
        assert!(!play.videos.is_empty() || !play.durl_fallback.is_empty());

        let (dm, curve) = client.fetch_danmaku(detail.cid, first.duration_sec).expect("danmaku");
        println!("Danmaku ok: count={} curve_pts={}", dm.len(), curve.len());

        let comments = client.fetch_comments(detail.aid).unwrap_or_default();
        println!("Comments ok: count={}", comments.len());

        let related = client.fetch_related(&detail.bvid).expect("related");
        println!("Related ok: count={}", related.len());

        let popular = client.fetch_popular(1).expect("popular");
        println!("Popular ok: count={}", popular.len());

        let search = client.search_videos("4K HDR").expect("search");
        println!("Search ok: count={}", search.len());

        let bangumi = client.fetch_bangumi_ranking().expect("bangumi");
        println!("Bangumi ok: count={}, first={}", bangumi.len(), bangumi[0].title);
        assert!(!bangumi.is_empty());

        let rooms = client.fetch_live_rooms(1).expect("live rooms");
        println!("Live rooms ok: count={}, first={} (room {})", rooms.len(), rooms[0].title, rooms[0].room_id);
        assert!(!rooms.is_empty());

        let live_play = client.fetch_live_play_info(rooms[0].room_id).expect("live play info");
        println!("Live play ok: room={} status={} urls={}", live_play.room_id, live_play.live_status, live_play.stream_urls.len());
        assert!(!live_play.stream_urls.is_empty());

        let live_auth = client.fetch_live_danmu_auth(live_play.room_id).expect("live danmu auth");
        println!("Live danmu auth ok: servers={} token_len={}", live_auth.servers.len(), live_auth.token.len());
        assert!(!live_auth.servers.is_empty());
    }
}
