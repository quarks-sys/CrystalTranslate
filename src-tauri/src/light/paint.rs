//! Pixels of the light: colors that stay in place around a rounded box, and a turning beam that
//! reveals them. Same design as `.waiting-light` in the interface, adapted from border-beam
//! (MIT, see public/third-party-notices.txt).

use std::f32::consts::TAU;

/// Directions the beam can point in. A power of two, so wrapping is a bit mask.
pub const STEPS: usize = 1024;

/// Position in percent, radii in px at 100% scaling, color
const SPOTS: [([f32; 2], [f32; 2], [u8; 3]); 9] = [
    ([33.0, -7.0], [70.0, 40.0], [255, 50, 100]),
    ([12.0, -5.0], [60.0, 35.0], [40, 140, 255]),
    ([2.0, 68.0], [40.0, 70.0], [50, 200, 80]),
    ([2.0, 68.0], [20.0, 35.0], [30, 185, 170]),
    ([74.0, 100.0], [180.0, 32.0], [100, 70, 255]),
    ([55.0, 100.0], [85.0, 26.0], [40, 140, 255]),
    ([94.0, 0.0], [74.0, 32.0], [255, 120, 40]),
    ([100.0, 27.0], [26.0, 42.0], [240, 50, 180]),
    ([100.0, 27.0], [52.0, 48.0], [180, 40, 240]),
];
/// Neighboring hues for a single chosen color, in the order of `SPOTS`
const HUE_SHIFT: [f32; 9] = [0.0, 12.0, 0.0, -12.0, 0.0, 12.0, -12.0, 0.0, 12.0];
const GLOW_DEPTH: f32 = 28.0;

/// (percent of a turn, strength)
const BEAM: [(f32, f32); 8] = [
    (30.0, 0.0), (36.0, 0.1), (44.0, 0.35), (52.0, 1.0),
    (80.0, 1.0), (86.0, 0.35), (92.0, 0.1), (95.0, 0.0),
];
const CORE: [(f32, f32); 7] = [
    (54.0, 0.0), (57.0, 0.1), (60.0, 0.3), (66.0, 0.8), (72.0, 0.3), (75.0, 0.1), (78.0, 0.0),
];

fn ramp(stops: &[(f32, f32)]) -> Vec<u32> {
    (0..STEPS)
        .map(|i| {
            let at = i as f32 * 100.0 / STEPS as f32;
            let value = stops
                .windows(2)
                .find(|w| at >= w[0].0 && at <= w[1].0)
                .map_or(0.0, |w| w[0].1 + (w[1].1 - w[0].1) * (at - w[0].0) / (w[1].0 - w[0].0));
            (value * 256.0).round() as u32
        })
        .collect()
}

fn to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn to_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let c = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (c * 255.0).round() as u8
}

/// Keep the hue of a chosen color, but make it bright or dark enough to be seen (Oklch)
fn tinted(rgb: [u8; 3], on_dark: bool, degrees: f32) -> [u8; 3] {
    let [r, g, b] = rgb.map(|c| to_linear(c as f32 / 255.0));
    let l = (0.412_221_5 * r + 0.536_332_5 * g + 0.051_446 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_397 * b).cbrt();
    let s = (0.088_302_5 * r + 0.281_718_8 * g + 0.629_978_7 * b).cbrt();
    let light = 0.210_454_3 * l + 0.793_617_8 * m - 0.004_072 * s;
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let b = 0.025_904 * l + 0.782_771_8 * m - 0.808_675_8 * s;

    let light = if on_dark { light.clamp(0.58, 0.85) } else { light.clamp(0.45, 0.64) };
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (a, b) = (a * cos - b * sin, a * sin + b * cos);

    let l = (light + 0.396_337_8 * a + 0.215_803_8 * b).powi(3);
    let m = (light - 0.105_561_3 * a - 0.063_854_2 * b).powi(3);
    let s = (light - 0.089_484_2 * a - 1.291_485_5 * b).powi(3);
    [
        to_srgb(4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_9 * s),
        to_srgb(-1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s),
        to_srgb(-0.004_196_1 * l - 0.703_418_6 * m + 1.707_614_7 * s),
    ]
}

/// "#rrggbb"; anything else means the colorful light
pub fn parse_color(value: &str) -> Option<[u8; 3]> {
    let hex = value.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let n = u32::from_str_radix(hex, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

struct Pixel {
    index: u32,
    /// Seen from the middle, in `STEPS`
    direction: u32,
    /// Premultiplied, as Windows stores it: alpha, red, green, blue from high to low
    color: u32,
    core: u32,
}

/// All four parts of a color times `by` / 256, two at a time. Keeps premultiplied colors valid.
fn dim(color: u32, by: u32) -> u32 {
    let low = ((color & 0x00ff_00ff) * by) >> 8 & 0x00ff_00ff;
    let high = (color >> 8 & 0x00ff_00ff) * by & 0xff00_ff00;
    low | high
}

/// Direction of a point seen from the middle, clockwise from the top, 0 to 1. The beam turns evenly
/// by angle, so along a wide box it rushes over the long sides and lingers at the ends. That is
/// wanted: at an even speed along the border the light looks flat.
fn direction(x: f32, y: f32) -> f32 {
    x.atan2(-y).rem_euclid(TAU) / TAU
}

/// Everything that does not change between two frames, so that a frame is only a few multiplications
pub struct Painter {
    pixels: Vec<Pixel>,
    beam: Vec<u32>,
    core: Vec<u32>,
    on_dark: bool,
}

impl Painter {
    pub fn new(width: usize, height: usize, scale: f32, tint: Option<[u8; 3]>, on_dark: bool) -> Self {
        let (w, h) = (width as f32, height as f32);
        let radius = (12.0 * scale).min(h / 2.0).min(w / 2.0);
        let depth = (GLOW_DEPTH * scale).min(h * 0.45);
        let line = (1.25 * scale).max(1.0);
        let (edge, glow) = if on_dark { (0.75, 0.5) } else { (0.7, 0.42) };
        // Wide boxes would otherwise have long stretches without any color
        let stretch = (w / (400.0 * scale)).clamp(1.0, 2.5);
        let colors: Vec<[f32; 3]> = SPOTS
            .iter()
            .zip(HUE_SHIFT)
            .map(|(&(_, _, rgb), shift)| match tint {
                Some(tint) => tinted(tint, on_dark, shift).map(f32::from),
                None => rgb.map(|c| (c as f32 * 1.15).min(255.0)),
            })
            .collect();

        let mut pixels = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let inner = depth.max(radius) + 1.0;
                if px > inner && px < w - inner && py > inner && py < h - inner {
                    continue;
                }
                // Distance to the edge of the rounded box, positive inside
                let (qx, qy) = ((px - w / 2.0).abs() - w / 2.0 + radius, (py - h / 2.0).abs() - h / 2.0 + radius);
                let inside = radius - qx.max(0.0).hypot(qy.max(0.0)) - qx.max(qy).min(0.0);
                let cover = (inside + 0.5).clamp(0.0, 1.0);
                if cover == 0.0 || inside > depth {
                    continue;
                }

                let (mut color, mut alpha) = ([0.0f32; 3], 0.0f32);
                for (&([cx, cy], [rx, ry], _), rgb) in SPOTS.iter().zip(&colors) {
                    let dx = (px - w * cx / 100.0) / (rx * scale * stretch);
                    let dy = (py - h * cy / 100.0) / (ry * scale);
                    let here = (1.0 - dx.hypot(dy)).max(0.0) * (1.0 - alpha);
                    alpha += here;
                    for (sum, c) in color.iter_mut().zip(rgb) {
                        *sum += c * here;
                    }
                }
                let on_line = (line - inside + 0.5).clamp(0.0, 1.0);
                let strength = cover * (on_line * edge + (1.0 - on_line) * glow * (1.0 - inside.max(0.0) / depth));
                let [r, g, b] = color.map(|c| (c * strength) as u8);
                let a = (alpha * 255.0 * strength).ceil() as u8;
                let core = (cover * on_line * edge * 255.0) as u32;
                if a == 0 && core == 0 {
                    continue;
                }
                let direction = direction(px - w / 2.0, py - h / 2.0) * STEPS as f32;
                pixels.push(Pixel {
                    index: (y * width + x) as u32,
                    direction: direction as u32,
                    color: u32::from_le_bytes([b.min(a), g.min(a), r.min(a), a]),
                    core,
                });
            }
        }
        Self { pixels, beam: ramp(&BEAM), core: ramp(&CORE), on_dark }
    }

    /// `turn` is the direction of the beam in `STEPS`. None shows all colors, for people who
    /// switched off animations in Windows.
    pub fn paint(&self, turn: Option<usize>, out: &mut [u32]) {
        // The bright tip lies over the color: white on dark, black on light
        let tip = if self.on_dark { 0x0101_0101 } else { 0x0100_0000 };
        let Some(turn) = turn else {
            for p in &self.pixels {
                out[p.index as usize] = p.color;
            }
            return;
        };
        let back = (STEPS - turn % STEPS) as u32;
        for p in &self.pixels {
            let at = ((p.direction + back) & (STEPS as u32 - 1)) as usize;
            let core = self.core[at] * p.core >> 8;
            out[p.index as usize] = core * tip + dim(p.color, self.beam[at] * (256 - core) >> 8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(w: usize, h: usize, tint: Option<[u8; 3]>, dark: bool, turn: Option<usize>) -> Vec<u32> {
        let mut out = vec![0; w * h];
        Painter::new(w, h, 1.5, tint, dark).paint(turn, &mut out);
        out
    }

    #[test]
    fn every_pixel_is_valid_premultiplied_color() {
        for dark in [true, false] {
            for tint in [None, Some([255, 255, 255]), Some([0, 0, 0]), Some([59, 130, 246])] {
                for turn in [None, Some(0), Some(700), Some(5000)] {
                    for pixel in frame(600, 84, tint, dark, turn) {
                        let [b, g, r, a] = pixel.to_le_bytes();
                        assert!(r <= a && g <= a && b <= a, "{pixel:08x}");
                    }
                }
            }
        }
    }

    #[test]
    fn beam_turns_and_leaves_the_middle_free() {
        let (w, h) = (600, 300);
        let lit = |turn, left: bool| -> u64 {
            let out = frame(w, h, None, true, Some(turn));
            assert_eq!(out[h / 2 * w + w / 2], 0);
            out.iter()
                .enumerate()
                .filter(|(i, _)| (i % w < w / 2) == left)
                .map(|(_, p)| (p >> 24) as u64)
                .sum()
        };
        assert!(lit(0, true) > 2 * lit(0, false));
        assert!(lit(STEPS / 2, false) > 2 * lit(STEPS / 2, true));
    }

    #[test]
    fn beam_turns_by_angle_like_in_our_own_windows() {
        for (x, y, expected) in [(0.0, -40.0, 0.0), (800.0, 0.0, 0.25), (0.0, 40.0, 0.5), (-800.0, 0.0, 0.75), (40.0, -40.0, 0.125)] {
            assert!((direction(x, y) - expected).abs() < 0.001);
        }
    }

    #[test]
    fn survives_tiny_and_odd_boxes() {
        for (w, h) in [(1, 1), (3, 40), (40, 3), (17, 17)] {
            frame(w, h, None, true, Some(10));
        }
    }

    #[test]
    fn chosen_colors_stay_visible() {
        assert!(tinted([255, 255, 255], false, 0.0)[0] < 160);
        assert!(tinted([0, 0, 0], true, 0.0)[0] > 90);
        let [r, _, b] = tinted([59, 130, 246], true, 0.0);
        assert!(b > r);
        assert_eq!(parse_color("#3b82f6"), Some([59, 130, 246]));
        assert_eq!(parse_color("colorful"), None);
        assert_eq!(parse_color("#12"), None);
        assert_eq!(parse_color("#+12345"), None);
    }
}
