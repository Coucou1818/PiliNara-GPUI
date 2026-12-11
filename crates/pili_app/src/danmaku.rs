use gpui::SharedString;
use pili_bili::DanmakuEntry;
use pili_core::danmaku_merge::{merge_segment, MergeConfig, MergeInputElem, MergeRequest};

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

const SCROLL_LANES: usize = 10;
const FIXED_LANES: usize = 4;

/// Runs optional `pili_core` Pakku smart merge (collapsing repeated spam walls like "加油" -> "加油 ×18")
/// and assigns every danmaku a permanent, non-overlapping lane so danmaku NEVER jitter or jump rows!
pub fn schedule_danmaku(raw: &[DanmakuEntry], enable_pakku_merge: bool) -> Vec<ScheduledDanmaku> {
    if raw.is_empty() {
        return Vec::new();
    }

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

    // 2. Greedy collision-free lane scheduler (reference stage width ~960px)
    let mut scroll_tail_free = [0.0f64; SCROLL_LANES];
    let mut scroll_head_end = [0.0f64; SCROLL_LANES];
    let mut top_free = [0.0f64; FIXED_LANES];
    let mut bot_free = [0.0f64; FIXED_LANES];

    let mut out = Vec::with_capacity(items.len());
    for (time_sec, mode, color_rgb, text, count) in items {
        let est_width = estimate_text_px(&text);
        if mode == 5 || mode == 4 {
            let dur = 4.2f64;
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
                    color_rgb: if color_rgb == 0 { 0xFFFFFF } else { color_rgb },
                    text: text.into(),
                    lane,
                    duration_sec: dur,
                    est_width_px: est_width,
                    merged_count: count,
                });
            }
        } else {
            // Smooth scrolling danmaku: slightly faster for longer text so all feel uniform
            let stage_w = 960.0f64;
            let dur = (8.8 - (est_width as f64 / 650.0).min(1.8)).clamp(6.8, 8.8);
            let speed = (stage_w + est_width as f64) / dur;
            // Time until this item's tail fully enters the right edge + breathing margin
            let enter_time = ((est_width as f64) + 34.0) / speed;
            let end_time = time_sec + dur;

            // Find first lane with zero right-edge overlap and zero catch-up collision
            let mut best_lane = None;
            for l in 0..SCROLL_LANES {
                if time_sec >= scroll_tail_free[l] && end_time >= scroll_head_end[l] {
                    best_lane = Some(l);
                    break;
                }
            }
            // If all 10 lanes are packed at a super-dense peak, drop excess low-count spam smoothly
            // instead of piling unreadable overlapping text walls (keep merged high-energy items!)
            let chosen = match best_lane {
                Some(l) => Some(l),
                None if count > 1 => {
                    // Pick the earliest-freeing lane for high-energy merged danmaku
                    scroll_tail_free
                        .iter()
                        .enumerate()
                        .min_by(|a, b| a.1.total_cmp(b.1))
                        .map(|(idx, _)| idx)
                }
                None => None,
            };

            if let Some(lane) = chosen {
                scroll_tail_free[lane] = time_sec + enter_time;
                scroll_head_end[lane] = end_time - 0.15;
                out.push(ScheduledDanmaku {
                    time_sec,
                    mode,
                    color_rgb: if color_rgb == 0 { 0xFFFFFF } else { color_rgb },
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
    w.clamp(36.0, 480.0)
}
