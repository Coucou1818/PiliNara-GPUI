use gpui::SharedString;
use pili_bili::DanmakuEntry;
use pili_core::danmaku_mask::parse_webmask_segment;
use pili_core::danmaku_merge::{merge_segment, MergeConfig, MergeInputElem, MergeRequest};

/// Granular user preferences for Bilibili Danmaku rendering & filtering.
#[derive(Debug, Clone)]
pub struct DanmakuPrefs {
    pub font_scale: f32,
    pub opacity: f32,
    pub speed: f32,
    pub area: f32,
    pub show_scroll: bool,
    pub show_top: bool,
    pub show_bottom: bool,
    pub show_color: bool,
    pub block_keywords: Vec<String>,
}

impl Default for DanmakuPrefs {
    fn default() -> Self {
        Self {
            font_scale: 1.0,
            opacity: 0.95,
            speed: 1.0,
            area: 0.65,
            show_scroll: true,
            show_top: true,
            show_bottom: true,
            show_color: true,
            block_keywords: Vec::new(),
        }
    }
}

/// Collision-free, lane-locked danmaku item ready for silky 60fps+ rendering.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct ScheduledDanmaku {
    pub time_sec: f64,
    pub mode: u8,
    pub color_rgb: u32,
    pub text: SharedString,
    pub lane: usize,
    pub duration_sec: f64,
    pub est_width_px: f32,
    pub merged_count: u32,
}

/// Parsed portrait anti-block silhouette timeline backed by `pili_core::danmaku_mask`.
#[derive(Debug, Clone, Default)]
pub struct WebMaskTimeline {
    /// Sorted list of `(time_sec, [x0, y0, x1, y1])` normalized in `0.0..=1.0` video viewport coords.
    pub frames: Vec<(f64, [f32; 4])>,
}

impl WebMaskTimeline {
    /// Extracts gzipped `.webmask` segments from raw Bilibili WebMask bytes using `pili_core::danmaku_mask`.
    pub fn from_webmask_bytes(raw: &[u8]) -> Self {
        let mut frames = Vec::new();
        // Scan for gzip magic header (0x1f 0x8b 0x08) segments inside Bilibili .webmask container
        let mut i = 0usize;
        let mut parsed_segments = 0usize;
        while i + 3 < raw.len() && parsed_segments < 8 {
            if raw[i] == 0x1f && raw[i + 1] == 0x8b && raw[i + 2] == 0x08 {
                let seg = parse_webmask_segment(&raw[i..]);
                if seg.ok {
                    if let Some(list) = seg.frames {
                        parsed_segments += 1;
                        for f in list {
                            let vb = f.v.unwrap_or([0.0, 0.0, 160.0, 90.0]);
                            let vw = vb[2].max(1.0) as f32;
                            let vh = vb[3].max(1.0) as f32;
                            if let Some(paths) = f.p {
                                if let Some(rect) = estimate_svg_paths_bbox(&paths, vw, vh) {
                                    frames.push((f.t as f64 / 1000.0, rect));
                                }
                            }
                        }
                    }
                    i += 16;
                    continue;
                }
            }
            i += 1;
        }
        frames.sort_by(|a, b| a.0.total_cmp(&b.0));
        Self { frames }
    }

    pub fn is_active(&self) -> bool {
        !self.frames.is_empty()
    }

    /// Returns normalized portrait bounding box `[x0, y0, x1, y1]` at playback timestamp `t_sec`.
    pub fn rect_at(&self, t_sec: f64) -> Option<[f32; 4]> {
        if self.frames.is_empty() {
            return None;
        }
        let idx = self.frames.partition_point(|(t, _)| *t <= t_sec);
        let cand = idx.saturating_sub(1);
        let (ft, rect) = self.frames.get(cand)?;
        if (t_sec - *ft).abs() <= 1.2 {
            Some(*rect)
        } else {
            None
        }
    }
}

fn estimate_svg_paths_bbox(
    paths: &[pili_core::danmaku_mask::MaskPathOut],
    vw: f32,
    vh: f32,
) -> Option<[f32; 4]> {
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    let mut nums = Vec::with_capacity(64);
    for p in paths {
        nums.clear();
        let mut cur = String::new();
        for ch in p.d.chars() {
            if ch.is_ascii_digit() || ch == '.' || (ch == '-' && cur.is_empty()) {
                cur.push(ch);
            } else if !cur.is_empty() {
                if let Ok(v) = cur.parse::<f32>() {
                    nums.push(v);
                }
                cur.clear();
            }
        }
        if !cur.is_empty() {
            if let Ok(v) = cur.parse::<f32>() {
                nums.push(v);
            }
        }
        for pair in nums.chunks_exact(2) {
            let x = (pair[0] / vw).clamp(0.0, 1.0);
            let y = (pair[1] / vh).clamp(0.0, 1.0);
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    if min_x < max_x && min_y < max_y {
        Some([min_x, min_y, max_x, max_y])
    } else {
        None
    }
}

/// Runs optional `pili_core` Pakku smart merge + granular user filters (types, keywords, area, speed, color)
/// and assigns every danmaku a permanent, non-overlapping lane so danmaku NEVER jitter or jump rows!
pub fn schedule_danmaku(
    raw: &[DanmakuEntry],
    enable_pakku_merge: bool,
    prefs: &DanmakuPrefs,
) -> Vec<ScheduledDanmaku> {
    if raw.is_empty() {
        return Vec::new();
    }

    let blocked_lower: Vec<String> = prefs
        .block_keywords
        .iter()
        .map(|k| k.trim().to_lowercase())
        .filter(|k| !k.is_empty())
        .collect();

    // 1. Optional Pakku smart merge powered by workspace `pili_core::danmaku_merge`
    let items: Vec<(f64, u8, u32, String, u32)> = if enable_pakku_merge {
        let current: Vec<MergeInputElem> = raw
            .iter()
            .enumerate()
            .map(|(i, d)| MergeInputElem {
                i,
                p: (d.time_sec * 1000.0) as i32,
                m: d.mode as i32,
                pl: 0,
                s: false,
                c: d.text.clone(),
            })
            .collect();
        let req = MergeRequest {
            config: MergeConfig {
                enabled: true,
                window_ms: 20_000,
                max_distance: 4,
                max_cosine: 60,
                representative_percent: 0,
                use_pinyin: false,
                cross_mode: false,
                skip_subtitle: true,
                skip_advanced: true,
                skip_bottom: false,
            },
            current,
            next: Vec::new(),
        };
        let resp = merge_segment(req);
        if resp.ok {
            if let Some(merged) = resp.items {
                merged
                    .into_iter()
                    .filter_map(|m| {
                        let orig = raw.get(m.src)?;
                        let base_text = m.c.as_deref().unwrap_or(&orig.text);
                        let count = m.n as u32;
                        let text = if count > 1 {
                            format!("{base_text} ×{count}")
                        } else {
                            base_text.to_string()
                        };
                        Some((
                            (m.p as f64) / 1000.0,
                            orig.mode,
                            orig.color_rgb,
                            text,
                            count,
                        ))
                    })
                    .collect()
            } else {
                raw.iter()
                    .map(|d| (d.time_sec, d.mode, d.color_rgb, d.text.clone(), 1))
                    .collect()
            }
        } else {
            raw.iter()
                .map(|d| (d.time_sec, d.mode, d.color_rgb, d.text.clone(), 1))
                .collect()
        }
    } else {
        raw.iter()
            .map(|d| (d.time_sec, d.mode, d.color_rgb, d.text.clone(), 1))
            .collect()
    };

    // 2. Greedy collision-free lane scheduler scaled by user's display area, font scale & speed!
    let scroll_lanes = ((12.0 * prefs.area.clamp(0.25, 1.0)).round() as usize).clamp(3, 12);
    let fixed_lanes = 4usize;
    let speed_mul = prefs.speed.clamp(0.5, 2.0) as f64;
    let font_scale = prefs.font_scale.clamp(0.6, 1.6);

    let mut scroll_tail_free = vec![0.0f64; scroll_lanes];
    let mut scroll_head_end = vec![0.0f64; scroll_lanes];
    let mut top_free = vec![0.0f64; fixed_lanes];
    let mut bot_free = vec![0.0f64; fixed_lanes];

    let mut out = Vec::with_capacity(items.len());
    for (time_sec, mode, color_rgb, text, count) in items {
        // Apply type filters
        if mode == 5 && !prefs.show_top {
            continue;
        }
        if mode == 4 && !prefs.show_bottom {
            continue;
        }
        if mode != 4 && mode != 5 && !prefs.show_scroll {
            continue;
        }
        // Apply keyword blocklist
        if !blocked_lower.is_empty() {
            let lower = text.to_lowercase();
            if blocked_lower.iter().any(|kw| lower.contains(kw)) {
                continue;
            }
        }

        let final_color = if !prefs.show_color || color_rgb == 0 {
            0xFFFFFF
        } else {
            color_rgb
        };
        let est_width = estimate_text_px(&text) * font_scale;

        if mode == 5 || mode == 4 {
            let dur = (4.2 / speed_mul).clamp(2.5, 6.5);
            let free_arr = if mode == 5 {
                &mut top_free
            } else {
                &mut bot_free
            };
            let mut chosen = None;
            for (l, free_t) in free_arr.iter().enumerate() {
                if time_sec >= *free_t {
                    chosen = Some(l);
                    break;
                }
            }
            if let Some(lane) = chosen {
                free_arr[lane] = time_sec + dur;
                out.push(ScheduledDanmaku {
                    time_sec,
                    mode,
                    color_rgb: final_color,
                    text: text.into(),
                    lane,
                    duration_sec: dur,
                    est_width_px: est_width,
                    merged_count: count,
                });
            }
        } else {
            let stage_w = 960.0f64;
            let base_dur = (8.8 - (est_width as f64 / 650.0).min(1.8)).clamp(6.8, 8.8);
            let dur = (base_dur / speed_mul).clamp(4.2, 13.0);
            let speed = (stage_w + est_width as f64) / dur;
            let enter_time = ((est_width as f64) + 34.0) / speed;
            let end_time = time_sec + dur;

            let mut best_lane = None;
            for l in 0..scroll_lanes {
                if time_sec >= scroll_tail_free[l] && end_time >= scroll_head_end[l] {
                    best_lane = Some(l);
                    break;
                }
            }
            let chosen = match best_lane {
                Some(l) => Some(l),
                None if count > 1 => scroll_tail_free
                    .iter()
                    .enumerate()
                    .min_by(|a, b| a.1.total_cmp(b.1))
                    .map(|(idx, _)| idx),
                None => None,
            };

            if let Some(lane) = chosen {
                scroll_tail_free[lane] = time_sec + enter_time;
                scroll_head_end[lane] = end_time - 0.15;
                out.push(ScheduledDanmaku {
                    time_sec,
                    mode,
                    color_rgb: final_color,
                    text: text.into(),
                    lane,
                    duration_sec: dur,
                    est_width_px: est_width,
                    merged_count: count,
                });
            }
        }
    }

    out.sort_by(|a, b| a.time_sec.total_cmp(&b.time_sec));
    out
}

fn estimate_text_px(s: &str) -> f32 {
    let mut w = 12.0f32;
    for c in s.chars() {
        if c.is_ascii() {
            w += 9.5;
        } else {
            w += 16.5;
        }
    }
    w.clamp(36.0, 520.0)
}
