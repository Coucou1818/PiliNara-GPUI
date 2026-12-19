use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UserProfile {
    pub is_login: bool,
    pub mid: u64,
    pub uname: String,
    pub face: String,
    pub level: u8,
    pub vip_status: i32,
    pub coins: f64,
}

#[derive(Debug, Clone)]
pub struct QrSession {
    pub url: String,
    pub qrcode_key: String,
    pub matrix_size: usize,
    pub modules: Vec<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QrPollState {
    WaitingScan,
    ScannedWaitConfirm,
    Expired,
    Success,
    Error(String),
}

#[derive(Debug, Clone)]
pub struct FeedVideo {
    pub bvid: String,
    pub aid: u64,
    pub cid: u64,
    pub title: String,
    pub cover_url: String,
    pub up_name: String,
    pub up_mid: u64,
    pub up_face: String,
    pub views: u64,
    pub danmaku_count: u64,
    pub duration_sec: u64,
    pub pubdate: i64,
    pub pub_time_text: String,
    pub badge: String,
}

#[derive(Debug, Clone)]
pub struct DynamicUpItem {
    pub mid: u64,
    pub uname: String,
    pub face: String,
    pub has_update: bool,
    pub is_live: bool,
    pub live_room_id: i64,
    pub live_title: String,
}

#[derive(Debug, Clone)]
pub struct VideoPage {
    pub index: usize,
    pub cid: u64,
    pub part_title: String,
    pub duration_sec: u64,
}

#[derive(Debug, Clone)]
pub struct VideoDetail {
    pub bvid: String,
    pub aid: u64,
    pub cid: u64,
    pub title: String,
    pub desc: String,
    pub cover_url: String,
    pub up_name: String,
    pub up_mid: u64,
    pub up_face: String,
    pub views: u64,
    pub danmaku_count: u64,
    pub likes: u64,
    pub coins: u64,
    pub favorites: u64,
    pub shares: u64,
    pub pubdate: i64,
    pub pages: Vec<VideoPage>,
}

#[derive(Debug, Clone)]
pub struct DashStream {
    pub id: u32,
    pub label: String,
    pub codec: String,
    pub bandwidth: u64,
    pub width: u32,
    pub height: u32,
    pub fps: String,
    pub urls: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct VolumeMeta {
    pub measured_i: f64,
    pub measured_lra: f64,
    pub measured_tp: f64,
    pub measured_threshold: f64,
    pub target_offset: f64,
    pub target_i: f64,
    pub target_tp: f64,
}

impl VolumeMeta {
    pub fn is_valid(&self) -> bool {
        self.measured_i != 0.0
            || self.measured_lra != 0.0
            || self.measured_tp != 0.0
            || self.measured_threshold != 0.0
    }

    /// Formats a safe FFmpeg 2-pass loudnorm parameter string strictly clamped to valid bounds.
    pub fn format_loudnorm_filter(&self) -> String {
        let lra = self.measured_lra.max(11.0).clamp(1.0, 50.0);
        let mut i = if self.target_i != 0.0 {
            self.target_i
        } else {
            -16.0
        };
        let tp = (if self.target_tp != 0.0 {
            self.target_tp
        } else {
            -1.5
        })
        .min(self.measured_tp)
        .clamp(-9.0, 0.0);
        let offset = self.target_offset.clamp(-99.0, 99.0);
        let mut measured_i = self.measured_i;
        if measured_i > 0.0 {
            i -= measured_i;
            measured_i = 0.0;
        }
        i = i.clamp(-70.0, -5.0);
        measured_i = measured_i.clamp(-99.0, 0.0);
        let safe_lra = self.measured_lra.clamp(0.0, 99.0);
        let safe_tp = self.measured_tp.clamp(-99.0, 99.0);
        let mut measured_thresh = self.measured_threshold;
        if measured_thresh > 0.0 {
            measured_thresh = 0.0;
        }
        measured_thresh = measured_thresh.clamp(-99.0, 0.0);

        format!(
            "loudnorm=LRA={lra:.2}:I={i:.2}:TP={tp:.2}:offset={offset:.2}:linear=true:measured_I={measured_i:.2}:measured_LRA={safe_lra:.2}:measured_TP={safe_tp:.2}:measured_thresh={measured_thresh:.2}"
        )
    }
}

#[derive(Debug, Clone)]
pub struct PlayUrlData {
    pub quality: u32,
    pub videos: Vec<DashStream>,
    pub audios: Vec<DashStream>,
    pub durl_fallback: Vec<String>,
    pub volume: Option<VolumeMeta>,
}

impl PlayUrlData {
    /// Picks the fastest, crispest default stream (preferring 4K/1080P60 SDR <= 120 for instant startup,
    /// while HDR 125 and Dolby Vision 126 remain 1-click selectable with automatic libplacebo tone-mapping).
    pub fn preferred_default_stream_idx(&self) -> usize {
        self.preferred_stream_idx(120, "HEVC")
    }

    /// Selects the best stream honoring user's preferred max quality (`qn`) and codec (`HEVC`/`AV1`/`AVC`).
    pub fn preferred_stream_idx(&self, preferred_qn: u32, preferred_codec: &str) -> usize {
        if self.videos.is_empty() {
            return 0;
        }
        // First try matching exact <= preferred_qn AND preferred codec
        if let Some(i) = self
            .videos
            .iter()
            .position(|v| v.id <= preferred_qn && v.codec.eq_ignore_ascii_case(preferred_codec))
        {
            return i;
        }
        // Next try any codec <= preferred_qn
        if let Some(i) = self.videos.iter().position(|v| v.id <= preferred_qn) {
            return i;
        }
        0
    }
}

#[derive(Debug, Clone)]
pub struct DanmakuEntry {
    pub time_sec: f64,
    pub mode: u8,
    pub font_size: u16,
    pub color_rgb: u32,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct CommentEntry {
    pub rpid: u64,
    pub mid: u64,
    pub author: String,
    pub face_url: String,
    pub level: u8,
    pub content: String,
    pub likes: u64,
    pub liked: bool,
    pub rcount: u64,
    pub ctime: i64,
    pub pictures: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SponsorSegment {
    pub uuid: String,
    pub start_sec: f64,
    pub end_sec: f64,
    pub category: String,
    pub action_type: String,
}

impl SponsorSegment {
    pub fn category_cn(&self) -> &'static str {
        match self.category.as_str() {
            "sponsor" => "恰饭/赞助",
            "selfpromo" => "自我推广",
            "interaction" => "三连提醒",
            "intro" => "片头/过场",
            "outro" => "片尾/鸣谢",
            "preview" => "预告/回顾",
            "music_offtopic" => "非音乐片段",
            _ => "空降跳过",
        }
    }

    pub fn color_hex(&self) -> u32 {
        match self.category.as_str() {
            "sponsor" => 0x22C55E,
            "selfpromo" => 0xEAB308,
            "interaction" => 0xEC4899,
            "intro" => 0x06B6D4,
            "outro" => 0x8B5CF6,
            _ => 0xF97316,
        }
    }
}

#[derive(Debug, Clone)]
pub struct VideoShotData {
    pub img_x_len: u32,
    pub img_y_len: u32,
    pub img_x_size: u32,
    pub img_y_size: u32,
    pub images: Vec<String>,
    pub index_sec: Vec<u32>,
}

#[derive(Debug, Clone)]
pub struct HistoryItem {
    pub kid: i64,
    pub business: String,
    pub bvid: String,
    pub aid: u64,
    pub cid: u64,
    pub title: String,
    pub cover_url: String,
    pub up_name: String,
    pub up_mid: u64,
    pub progress_sec: i64,
    pub duration_sec: u64,
    pub view_at: i64,
    pub tag_name: String,
}

#[derive(Debug, Clone)]
pub struct FavFolder {
    pub id: u64,
    pub title: String,
    pub media_count: u64,
}

#[derive(Debug, Clone, Default)]
pub struct UpSpaceProfile {
    pub mid: u64,
    pub uname: String,
    pub face: String,
    pub sign: String,
    pub fans: u64,
    pub following: u64,
    pub archive_count: u64,
    pub is_following: bool,
    pub level: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicTab {
    All,
    Video,
    Draw,
    Bangumi,
}

impl DynamicTab {
    pub const ALL_TABS: [Self; 4] = [Self::All, Self::Video, Self::Draw, Self::Bangumi];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::Video => "投稿视频",
            Self::Draw => "图文/转发",
            Self::Bangumi => "番剧",
        }
    }

    pub fn api_type(self) -> &'static str {
        match self {
            Self::All | Self::Draw => "all",
            Self::Video => "video",
            Self::Bangumi => "pgc",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DynamicRichItem {
    pub id_str: String,
    pub kind: String,
    pub author_name: String,
    pub author_mid: u64,
    pub author_face: String,
    pub pub_time: String,
    pub text: String,
    pub images: Vec<String>,
    pub video: Option<FeedVideo>,
    pub orig_author: Option<String>,
    pub orig_text: Option<String>,
    pub orig_video: Option<FeedVideo>,
    pub likes: u64,
    pub comments: u64,
    pub forwards: u64,
}

#[derive(Debug, Clone)]
pub struct BangumiEpisode {
    pub ep_id: u64,
    pub aid: u64,
    pub cid: u64,
    pub bvid: String,
    pub title: String,
    pub long_title: String,
    pub badge: String,
    pub duration_sec: u64,
    pub cover: String,
}

#[derive(Debug, Clone)]
pub struct BangumiDetail {
    pub season_id: u64,
    pub title: String,
    pub cover: String,
    pub evaluate: String,
    pub rating: String,
    pub areas: String,
    pub new_ep_desc: String,
    pub following: bool,
    pub episodes: Vec<BangumiEpisode>,
}

#[derive(Debug, Clone, Default)]
pub struct VideoRelation {
    pub liked: bool,
    pub coins: u8,
    pub favored: bool,
    pub following: bool,
}

#[derive(Debug, Clone)]
pub struct LiveRoomItem {
    pub room_id: i64,
    pub uid: u64,
    pub title: String,
    pub uname: String,
    pub face: String,
    pub cover: String,
    pub area_name: String,
    pub online: u64,
}

#[derive(Debug, Clone)]
pub struct LivePlayInfo {
    pub room_id: i64,
    pub live_status: i32,
    pub stream_urls: Vec<String>,
    pub title: String,
    pub uname: String,
    pub face: String,
    pub online: u64,
}

#[derive(Debug, Clone)]
pub struct LiveDanmuAuth {
    pub token: String,
    pub servers: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct BangumiRankItem {
    pub season_id: u64,
    pub title: String,
    pub cover: String,
    pub new_ep_desc: String,
    pub rating: String,
    pub views: u64,
    pub badge: String,
}

// ============================================================================
// M5 Models: AI Summary, Weekly Must-Watch, Subtitles, Message Center
// ============================================================================

#[derive(Debug, Clone)]
pub struct AiOutlinePart {
    pub title: String,
    pub timestamp_sec: f64,
    pub points: Vec<(f64, String)>,
}

#[derive(Debug, Clone)]
pub struct AiSummary {
    pub summary: String,
    pub outline: Vec<AiOutlinePart>,
}

#[derive(Debug, Clone)]
pub struct WeeklySeriesEntry {
    pub number: u32,
    pub subject: String,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct BccSubtitleItem {
    pub id: u64,
    pub lan: String,
    pub lan_doc: String,
    pub subtitle_url: String,
}

#[derive(Debug, Clone, Default)]
pub struct MessageUnread {
    pub reply: u32,
    pub at: u32,
    pub like: u32,
    pub sys_msg: u32,
}

impl MessageUnread {
    pub fn total(&self) -> u32 {
        self.reply + self.at + self.like + self.sys_msg
    }
}

#[derive(Debug, Clone)]
pub struct MessageItem {
    pub id: u64,
    pub sender: String,
    pub title: String,
    pub preview: String,
    pub time_text: String,
    pub bvid: Option<String>,
}

pub fn quality_label(qn: u32) -> &'static str {
    match qn {
        127 => "8K 超高清",
        126 => "杜比视界",
        125 => "HDR 真彩",
        120 => "4K 超清",
        116 => "1080P 60帧",
        112 => "1080P 高码率",
        80 => "1080P 高清",
        64 => "720P 高清",
        32 => "480P 清晰",
        16 => "360P 流畅",
        _ => "标清",
    }
}

pub fn format_count(n: u64) -> String {
    if n >= 100_000_000 {
        format!("{:.1}亿", n as f64 / 100_000_000.0)
    } else if n >= 10_000 {
        format!("{:.1}万", n as f64 / 10_000.0)
    } else {
        n.to_string()
    }
}

pub fn format_duration(sec: u64) -> String {
    let h = sec / 3600;
    let m = (sec % 3600) / 60;
    let s = sec % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

pub fn format_relative_time(pubdate: i64) -> String {
    if pubdate <= 0 {
        return "刚刚".into();
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(pubdate);
    let diff = (now - pubdate).max(0);
    if diff < 60 {
        "刚刚".into()
    } else if diff < 3600 {
        format!("{}分钟前", diff / 60)
    } else if diff < 86400 {
        format!("{}小时前", diff / 3600)
    } else if diff < 86400 * 30 {
        format!("{}天前", diff / 86400)
    } else if diff < 86400 * 365 {
        format!("{}个月前", diff / (86400 * 30))
    } else {
        format!("{}年前", diff / (86400 * 365))
    }
}

/// Extracts a Bilibili BV ID (`BV` + 10 base58 alphanumeric chars) from raw text or a full URL.
pub fn extract_bvid(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    if bytes.len() < 12 {
        return None;
    }
    for i in 0..=bytes.len() - 12 {
        if (bytes[i] == b'B' || bytes[i] == b'b')
            && (bytes[i + 1] == b'V' || bytes[i + 1] == b'v')
        {
            let rest = &bytes[i + 2..i + 12];
            if rest.iter().all(|b| b.is_ascii_alphanumeric()) {
                let tail = std::str::from_utf8(rest).ok()?;
                return Some(format!("BV{tail}"));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_bvid() {
        assert_eq!(
            extract_bvid("https://www.bilibili.com/video/BV1GJ411x7h7/?spm=1"),
            Some("BV1GJ411x7h7".into())
        );
        assert_eq!(extract_bvid("bv1xx411c7mD"), Some("BV1xx411c7mD".into()));
        assert_eq!(extract_bvid("小米15评测"), None);
    }
}
