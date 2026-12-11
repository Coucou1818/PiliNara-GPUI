use gpui::RenderImage;
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use std::sync::Arc;

/// Generates crisp procedural cinematic BGRA artwork for M1 offline preview cards & player stage
/// (GPUI RenderImage expects BGRA pixel layout on Windows).
pub fn generate_cover(seed: usize, w: u32, h: u32) -> Arc<RenderImage> {
    let palettes: [([f32; 3], [f32; 3], [f32; 3]); 8] = [
        // 0: 小米15 Pro 科技青黑金属
        ([15.0, 23.0, 38.0], [28.0, 68.0, 108.0], [56.0, 189.0, 248.0]),
        // 1: 新海诚霸权新番 暮光云海
        ([45.0, 36.0, 74.0], [198.0, 106.0, 118.0], [248.0, 198.0, 148.0]),
        // 2: 川西雪山 4K HDR 冰蓝峰巅
        ([18.0, 36.0, 62.0], [92.0, 134.0, 178.0], [225.0, 238.0, 250.0]),
        // 3: 黑神话悟空 暗金神韵
        ([20.0, 17.0, 14.0], [88.0, 62.0, 34.0], [218.0, 168.0, 82.0]),
        // 4: 豚骨拉面 暖光美食
        ([34.0, 22.0, 16.0], [156.0, 86.0, 42.0], [244.0, 196.0, 118.0]),
        // 5: 量子计算 深邃紫青
        ([14.0, 18.0, 38.0], [56.0, 48.0, 128.0], [45.0, 212.0, 191.0]),
        // 6: 春日交响 音乐厅暖金红
        ([28.0, 16.0, 24.0], [142.0, 56.0, 68.0], [246.0, 176.0, 112.0]),
        // 7: 国漫崛起 炽烈青橙
        ([18.0, 28.0, 40.0], [186.0, 92.0, 48.0], [242.0, 210.0, 132.0]),
    ];

    let (c0, c1, c2) = palettes[seed % palettes.len()];
    let mut raw = vec![0u8; (w * h * 4) as usize];
    let wf = w as f32;
    let hf = h as f32;

    let orb_x = match seed % 3 {
        0 => 0.68,
        1 => 0.34,
        _ => 0.52,
    };
    let orb_y = match seed % 2 {
        0 => 0.36,
        _ => 0.48,
    };

    for y in 0..h {
        let ny = y as f32 / hf;
        for x in 0..w {
            let nx = x as f32 / wf;
            // Diagonal atmospheric base gradient
            let t = (nx * 0.55 + ny * 0.65).clamp(0.0, 1.0);
            let mut r = c0[0] * (1.0 - t) + c1[0] * t;
            let mut g = c0[1] * (1.0 - t) + c1[1] * t;
            let mut b = c0[2] * (1.0 - t) + c1[2] * t;

            // Soft radial cinematic light bloom
            let dx = (nx - orb_x) * 1.4;
            let dy = ny - orb_y;
            let dist = (dx * dx + dy * dy).sqrt();
            let glow = (1.0 - dist * 1.45).clamp(0.0, 1.0).powi(2);
            r += (c2[0] - r) * glow * 0.78;
            g += (c2[1] - g) * glow * 0.78;
            b += (c2[2] - b) * glow * 0.78;

            // Subtle horizon silhouette wave for depth
            let ridge = 0.72
                + 0.06 * ((nx * 5.2 + seed as f32).sin())
                + 0.03 * ((nx * 11.7 - seed as f32 * 0.7).cos());
            if ny > ridge {
                let shade = ((ny - ridge) * 7.0).clamp(0.0, 0.58);
                r *= 1.0 - shade;
                g *= 1.0 - shade;
                b *= 1.0 - shade;
            }

            // Subtle vignette
            let vx = (nx - 0.5) * 1.6;
            let vy = (ny - 0.5) * 1.6;
            let vig = (1.0 - (vx * vx + vy * vy) * 0.22).clamp(0.65, 1.0);

            let idx = ((y * w + x) * 4) as usize;
            // BGRA order!
            raw[idx] = (b * vig).clamp(0.0, 255.0) as u8;
            raw[idx + 1] = (g * vig).clamp(0.0, 255.0) as u8;
            raw[idx + 2] = (r * vig).clamp(0.0, 255.0) as u8;
            raw[idx + 3] = 255;
        }
    }

    let img = RgbaImage::from_raw(w, h, raw).expect("valid cover buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

/// Generates a lush summer sky & rain-slicked railway station placeholder frame (matching Mockup 3)
/// when no local video file has been opened yet.
pub fn generate_stage_backdrop(w: u32, h: u32) -> Arc<RenderImage> {
    let mut raw = vec![0u8; (w * h * 4) as usize];
    let wf = w as f32;
    let hf = h as f32;

    for y in 0..h {
        let ny = y as f32 / hf;
        for x in 0..w {
            let nx = x as f32 / wf;
            let (mut r, mut g, mut b) = if ny < 0.62 {
                // Makoto Shinkai deep azure -> luminous summer cloud horizon
                let st = (ny / 0.62).clamp(0.0, 1.0);
                let sr = 28.0 * (1.0 - st) + 178.0 * st;
                let sg = 92.0 * (1.0 - st) + 216.0 * st;
                let sb = 188.0 * (1.0 - st) + 245.0 * st;

                // Cumulus cloud bank
                let cx = (nx - 0.54) * 2.1;
                let cy = (ny - 0.36) * 3.1;
                let cloud_d = (cx * cx + cy * cy).sqrt()
                    - 0.14 * (nx * 13.0).sin()
                    - 0.08 * (ny * 19.0).cos();
                let cloud = (1.0 - cloud_d * 1.25).clamp(0.0, 1.0);
                let cr = sr + (250.0 - sr) * cloud * 0.85;
                let cg = sg + (246.0 - sg) * cloud * 0.85;
                let cb = sb + (242.0 - sb) * cloud * 0.82;
                (cr, cg, cb)
            } else {
                // Wet railway platform & sky reflection puddle
                let gt = ((ny - 0.62) / 0.38).clamp(0.0, 1.0);
                let gr = 74.0 * (1.0 - gt) + 34.0 * gt;
                let gg = 92.0 * (1.0 - gt) + 46.0 * gt;
                let gb = 112.0 * (1.0 - gt) + 64.0 * gt;

                // Perspective rail lines converging to (0.39, 0.62)
                let dy = (ny - 0.62).max(0.004);
                let slope = (nx - 0.39) / dy;
                let on_rail = (slope - 0.35).abs() < 0.04
                    || (slope - 0.92).abs() < 0.04
                    || (slope + 0.55).abs() < 0.045;
                let reflection = ((nx - 0.28).abs() < 0.14 && gt > 0.12) as i32 as f32;
                let rr = if on_rail {
                    185.0
                } else {
                    gr + reflection * 56.0
                };
                let rg = if on_rail {
                    195.0
                } else {
                    gg + reflection * 78.0
                };
                let rb = if on_rail {
                    210.0
                } else {
                    gb + reflection * 102.0
                };
                (rr, rg, rb)
            };

            // Warm sunbeam glow near cloud edge
            let sx = (nx - 0.52) * 1.4;
            let sy = ny - 0.44;
            let sun = (1.0 - (sx * sx + sy * sy).sqrt() * 2.2)
                .clamp(0.0, 1.0)
                .powi(2);
            r += (255.0 - r) * sun * 0.32;
            g += (232.0 - g) * sun * 0.28;
            b += (186.0 - b) * sun * 0.18;

            // Gentle bottom readability gradient for floating player bar
            if ny > 0.78 {
                let fade = ((ny - 0.78) / 0.22).clamp(0.0, 1.0) * 0.42;
                r *= 1.0 - fade;
                g *= 1.0 - fade;
                b *= 1.0 - fade;
            }

            let idx = ((y * w + x) * 4) as usize;
            raw[idx] = b.clamp(0.0, 255.0) as u8;
            raw[idx + 1] = g.clamp(0.0, 255.0) as u8;
            raw[idx + 2] = r.clamp(0.0, 255.0) as u8;
            raw[idx + 3] = 255;
        }
    }

    let img = RgbaImage::from_raw(w, h, raw).expect("valid backdrop buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}
