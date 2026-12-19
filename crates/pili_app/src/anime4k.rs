//! M5-D Anime4K GLSL shader preset locator & GPU `libass` danmaku `.ass` generator.

use std::path::{Path, PathBuf};

use pili_bili::DanmakuEntry;

use crate::theme::storage_dir;

/// Locates bundled `assets/anime4k/` directory across portable dist, cargo run, and cwd.
pub fn locate_anime4k_dir() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("anime4k"));
            candidates.push(dir.join("assets").join("anime4k"));
            if let Some(parent2) = dir.parent().and_then(|p| p.parent()) {
                candidates.push(parent2.join("assets").join("anime4k"));
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("assets").join("anime4k"));
    }
    candidates.push(storage_dir().join("anime4k"));
    candidates.into_iter().find(|p| p.is_dir())
}

pub fn anime4k_preset_label(preset: &str) -> &'static str {
    match preset {
        "mode_a_fast" => "Mode A 快速（S）",
        "mode_a_hq" => "Mode A 均衡（M）",
        "restore_m" => "动画降噪修复（M）",
        _ => "关闭超分",
    }
}

/// Resolves semicolon-separated GLSL shader paths for `libmpv`'s `glsl-shaders` option on Windows.
pub fn resolve_glsl_shaders(preset: &str) -> String {
    if preset == "off" || preset.is_empty() {
        return String::new();
    }
    let Some(dir) = locate_anime4k_dir() else {
        return String::new();
    };
    let names: &[&str] = match preset {
        "mode_a_fast" => &[
            "Anime4K_Clamp_Highlights.glsl",
            "Anime4K_Restore_CNN_S.glsl",
            "Anime4K_Upscale_CNN_x2_S.glsl",
            "Anime4K_AutoDownscalePre_x2.glsl",
        ],
        "mode_a_hq" => &[
            "Anime4K_Clamp_Highlights.glsl",
            "Anime4K_Restore_CNN_M.glsl",
            "Anime4K_Upscale_CNN_x2_M.glsl",
            "Anime4K_AutoDownscalePre_x2.glsl",
            "Anime4K_AutoDownscalePre_x4.glsl",
        ],
        "restore_m" => &[
            "Anime4K_Clamp_Highlights.glsl",
            "Anime4K_Restore_CNN_M.glsl",
        ],
        _ => &[],
    };
    names
        .iter()
        .map(|n| dir.join(n))
        .filter(|p| p.exists())
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(";")
}

/// Generates a crisp GPU-ready `.ass` danmaku subtitle file for `libmpv` `libass` rendering in zero-copy `HWND` mode.
pub fn write_danmaku_ass(entries: &[DanmakuEntry], opacity: f32, font_scale: f32) -> Result<PathBuf, String> {
    let alpha = ((1.0 - opacity.clamp(0.15, 1.0)) * 255.0).round() as u8;
    let font_size = (34.0 * font_scale.clamp(0.7, 1.5)).round() as u32;
    let mut out = format!(
        "[Script Info]\nScriptType: v4.00+\nPlayResX: 1920\nPlayResY: 1080\nWrapStyle: 2\n\n\
         [V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
         Style: Default,Microsoft YaHei UI,{font_size},&H{alpha:02X}FFFFFF,&H00FFFFFF,&H{alpha:02X}000000,&H80000000,1,0,0,0,100,100,0,0,1,2,1,2,10,10,10,1\n\n\
         [Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n"
    );

    let mut scroll_lanes = [0.0f64; 14];
    for dm in entries.iter().take(2500) {
        let start = dm.time_sec.max(0.0);
        let text = dm.text.replace('{', "(").replace('}', ")").replace('\n', " ");
        if text.trim().is_empty() {
            continue;
        }
        let r = (dm.color_rgb >> 16) & 0xFF;
        let g = (dm.color_rgb >> 8) & 0xFF;
        let b = dm.color_rgb & 0xFF;
        let col_tag = format!("\\c&H{b:02X}{g:02X}{r:02X}&");
        match dm.mode {
            5 => {
                // Top pinned
                let end = start + 4.5;
                out.push_str(&format!(
                    "Dialogue: 2,{},{},Default,,0,0,0,,{{\\an8{col_tag}}}{text}\n",
                    fmt_ass_time(start),
                    fmt_ass_time(end)
                ));
            }
            4 => {
                // Bottom pinned
                let end = start + 4.5;
                out.push_str(&format!(
                    "Dialogue: 2,{},{},Default,,0,0,0,,{{\\an2{col_tag}}}{text}\n",
                    fmt_ass_time(start),
                    fmt_ass_time(end)
                ));
            }
            _ => {
                // Scrolling right -> left
                let dur = 8.5;
                let end = start + dur;
                let mut lane = 0usize;
                for (i, free_at) in scroll_lanes.iter().enumerate() {
                    if *free_at <= start {
                        lane = i;
                        break;
                    }
                }
                scroll_lanes[lane] = start + 1.8;
                let y = 58 + lane * 44;
                let approx_w = (text.chars().count() as i32 * 24).max(160);
                out.push_str(&format!(
                    "Dialogue: 1,{},{},Default,,0,0,0,,{{\\move({},{},{},{}){col_tag}}}{text}\n",
                    fmt_ass_time(start),
                    fmt_ass_time(end),
                    1920 + approx_w / 2,
                    y,
                    -(approx_w / 2),
                    y
                ));
            }
        }
    }

    let path: PathBuf = storage_dir().join("gpu_danmaku_live.ass");
    std::fs::write(&path, out).map_err(|e| format!("写入 GPU ASS 弹幕失败：{e}"))?;
    Ok(path)
}

fn fmt_ass_time(sec: f64) -> String {
    let cs = (sec.max(0.0) * 100.0).round() as u64;
    let h = cs / 360_000;
    let m = (cs % 360_000) / 6_000;
    let s = (cs % 6_000) / 100;
    let rem = cs % 100;
    format!("{h}:{m:02}:{s:02}.{rem:02}")
}

/// Checks if Anime4K GLSL directory contains shader files.
pub fn count_installed_shaders() -> usize {
    locate_anime4k_dir()
        .and_then(|d| std::fs::read_dir(d).ok())
        .map(|it| {
            it.filter_map(|e| e.ok())
                .filter(|e| {
                    e.path()
                        .extension()
                        .and_then(|x| x.to_str())
                        .map(|x| x.eq_ignore_ascii_case("glsl"))
                        .unwrap_or(false)
                })
                .count()
        })
        .unwrap_or(0)
}

/// Ensures unused helper warning never triggers.
#[allow(dead_code)]
fn _path_exists(p: &Path) -> bool {
    p.exists()
}
