//! Pixels of the light: the medium size of border-beam with its own values (MIT, see
//! public/third-party-notices.txt), the same as `.waiting-light` in the interface. Colors stay in
//! place around the box, and a turning beam reveals them. It is soft on purpose: making it
//! stronger turns light into a colored outline.

use std::f32::consts::TAU;
use std::sync::OnceLock;

/// Directions the beam can point in. A power of two, so wrapping is a bit mask.
pub const STEPS: usize = 1024;
const MASK: usize = STEPS - 1;
/// The slow drift of the hue reaches every pixel once in this many frames
const DRIFT_FRAMES: usize = 24;

/// Position in percent, radii on the line and in the glow in px at 100% scaling, color
type Spot = ([f32; 2], [f32; 2], [f32; 2], [u8; 3]);
const SPOTS: [Spot; 9] = [
    ([33.0, -7.4], [70.0, 40.0], [63.0, 36.0], [255, 50, 100]),
    ([12.0, -5.0], [60.0, 35.0], [54.0, 32.0], [40, 140, 255]),
    ([2.1, 68.3], [40.0, 70.0], [36.0, 63.0], [50, 200, 80]),
    ([2.1, 68.3], [20.0, 35.0], [18.0, 32.0], [30, 185, 170]),
    ([74.4, 100.0], [180.0, 32.0], [162.0, 29.0], [100, 70, 255]),
    ([55.0, 100.0], [85.0, 26.0], [77.0, 23.0], [40, 140, 255]),
    ([93.9, 0.0], [74.0, 32.0], [67.0, 29.0], [255, 120, 40]),
    ([100.0, 27.1], [26.0, 42.0], [23.0, 38.0], [240, 50, 180]),
    ([100.0, 27.1], [52.0, 48.0], [47.0, 43.0], [180, 40, 240]),
];
const GLOW_ALPHA: f32 = 0.45;
const GLOW_DEPTH: f32 = 28.0;
const BRIGHTNESS: f32 = 1.3;
/// Neighboring hues for a single chosen color, in the order of `SPOTS`
const HUE_SHIFT: [f32; 9] = [0.0, 12.0, 0.0, -12.0, 0.0, 12.0, -12.0, 0.0, 12.0];

/// (percent of a turn, strength)
type Stops = &'static [(f32, f32)];

struct Look {
    line: f32,
    glow: f32,
    bloom: f32,
    rim: f32,
    saturation: f32,
    tip: Stops,
    bloom_tip: Stops,
}

const BEAM: Stops = &[
    (30.0, 0.0), (36.0, 0.1), (44.0, 0.35), (52.0, 1.0),
    (80.0, 1.0), (86.0, 0.35), (92.0, 0.1), (95.0, 0.0),
];
const ON_DARK: Look = Look {
    line: 0.26,
    glow: 0.42,
    bloom: 0.24,
    rim: 0.27,
    saturation: 1.2,
    tip: &[
        (54.0, 0.0), (57.0, 0.1), (60.0, 0.3), (63.0, 0.6), (66.0, 0.75),
        (69.0, 0.6), (72.0, 0.3), (75.0, 0.1), (78.0, 0.0),
    ],
    bloom_tip: &[
        (58.0, 0.0), (62.0, 0.03), (65.0, 0.08), (67.0, 0.2), (69.0, 0.45), (70.0, 0.85),
        (70.5, 0.85), (71.5, 0.45), (73.0, 0.2), (75.0, 0.08), (78.0, 0.03), (82.0, 0.0),
    ],
};
const ON_LIGHT: Look = Look {
    line: 0.12,
    glow: 0.26,
    bloom: 0.34,
    rim: 0.14,
    saturation: 1.5,
    tip: &[
        (54.0, 0.0), (57.0, 0.08), (60.0, 0.2), (63.0, 0.4), (66.0, 0.55),
        (69.0, 0.4), (72.0, 0.2), (75.0, 0.08), (78.0, 0.0),
    ],
    bloom_tip: &[
        (58.0, 0.0), (62.0, 0.02), (65.0, 0.08), (67.0, 0.2), (69.0, 0.4), (70.0, 0.6),
        (70.5, 0.6), (71.5, 0.4), (73.0, 0.2), (75.0, 0.08), (78.0, 0.02), (82.0, 0.0),
    ],
};

fn ramp(stops: Stops) -> Vec<f32> {
    (0..STEPS)
        .map(|i| {
            let at = i as f32 * 100.0 / STEPS as f32;
            stops
                .windows(2)
                .find(|w| at >= w[0].0 && at <= w[1].0)
                .map_or(0.0, |w| w[0].1 + (w[1].1 - w[0].1) * (at - w[0].0) / (w[1].0 - w[0].0))
        })
        .collect()
}

/// The original blurs the tip by 8 px. Seen as a part of a turn that is little at the far ends of a
/// wide box and a lot next to its middle, so there is one version for every doubling.
const SOFTEST: usize = 8;

fn softened(tip: &[f32], level: usize) -> Vec<f32> {
    let spread = 0.001 * STEPS as f32 * (1 << level) as f32;
    let reach = (spread * 2.5).ceil() as i32;
    let weights: Vec<f32> = (-reach..=reach).map(|i| (-0.5 * (i as f32 / spread).powi(2)).exp()).collect();
    let all: f32 = weights.iter().sum();
    (0..STEPS as i32)
        .map(|at| {
            let near = (at - reach..).zip(&weights);
            near.map(|(i, weight)| tip[i as usize & MASK] * weight).sum::<f32>() / all
        })
        .collect()
}

pub const EASE: [f32; 4] = [0.25, 0.1, 0.25, 1.0];
const EASE_IN_OUT: [f32; 4] = [0.42, 0.0, 0.58, 1.0];

/// The timing curves of CSS
pub fn ease(x: f32, [x1, y1, x2, y2]: [f32; 4]) -> f32 {
    if x <= 0.0 || x >= 1.0 {
        return x.clamp(0.0, 1.0);
    }
    let curve = |a: f32, b: f32, t: f32| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..18 {
        let middle = (low + high) / 2.0;
        if curve(x1, x2, middle) < x { low = middle } else { high = middle }
    }
    curve(y1, y2, (low + high) / 2.0)
}

type Matrix = [[f32; 3]; 3];

fn multiply(a: Matrix, b: Matrix) -> Matrix {
    let mut out = [[0.0; 3]; 3];
    for (row, line) in out.iter_mut().enumerate() {
        for (column, value) in line.iter_mut().enumerate() {
            *value = (0..3).map(|i| a[row][i] * b[i][column]).sum();
        }
    }
    out
}

/// hue-rotate(degrees) brightness(1.3) saturate(amount), as browsers calculate it
fn color_filter(degrees: f32, amount: f32) -> Matrix {
    let (s, c) = degrees.to_radians().sin_cos();
    let hue = [
        [0.213 + c * 0.787 - s * 0.213, 0.715 - c * 0.715 - s * 0.715, 0.072 - c * 0.072 + s * 0.928],
        [0.213 - c * 0.213 + s * 0.143, 0.715 + c * 0.285 + s * 0.140, 0.072 - c * 0.072 - s * 0.283],
        [0.213 - c * 0.213 - s * 0.787, 0.715 - c * 0.715 + s * 0.715, 0.072 + c * 0.928 + s * 0.072],
    ];
    let m = amount;
    let saturate = [
        [0.213 + 0.787 * m, 0.715 - 0.715 * m, 0.072 - 0.072 * m],
        [0.213 - 0.213 * m, 0.715 + 0.285 * m, 0.072 - 0.072 * m],
        [0.213 - 0.213 * m, 0.715 - 0.715 * m, 0.072 + 0.928 * m],
    ];
    multiply(saturate, hue.map(|row| row.map(|v| v * BRIGHTNESS)))
}

/// On a premultiplied color, where no part may be larger than the alpha
fn filtered(filter: &Matrix, [r, g, b, a]: [f32; 4]) -> [f32; 4] {
    let part = |row: &[f32; 3]| (row[0] * r + row[1] * g + row[2] * b).clamp(0.0, a);
    [part(&filter[0]), part(&filter[1]), part(&filter[2]), a]
}

fn to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

/// Keep the hue of a chosen color, but make it bright or dark enough to be seen (Oklch)
fn tinted(rgb: [u8; 3], on_dark: bool, degrees: f32) -> [f32; 3] {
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

/// Direction of a point seen from the middle, clockwise from the top, 0 to 1. The beam turns evenly
/// by angle, so along a wide box it rushes over the long sides and lingers at the ends. That is
/// wanted: at an even speed along the border the light looks flat.
fn direction(x: f32, y: f32) -> f32 {
    x.atan2(-y).rem_euclid(TAU) / TAU
}

/// Strength of the glow across one axis: full at both edges, gone 28 px inside. In a box lower than
/// twice that, the second edge only gets what is left, exactly as the original does.
fn fade(at: f32, length: f32, depth: f32) -> f32 {
    if at < depth {
        return 1.0 - at / depth;
    }
    let start = (length - depth).max(depth);
    if at <= start || length <= start { 0.0 } else { (at - start) / (length - start) }
}

/// A pixel of the glow. Two parts of the color share a number, with 8 more bits than the screen has,
/// because the glow is so faint that it would show steps otherwise.
struct Glow {
    index: u32,
    direction: u32,
    red_blue: u64,
    alpha_green: u64,
    /// Spreads what is left of those bits over neighboring pixels
    dither: u64,
    color: [f32; 4],
}

/// A pixel of the thin line, drawn over the glow
struct Line {
    index: u32,
    direction: u32,
    /// Which version of the blurred tip
    soft: usize,
    cover: f32,
    color: [f32; 4],
    shown: [f32; 4],
}

/// Strength of every part of the beam around a whole turn
struct Ramps {
    beam: Vec<f32>,
    beam_fixed: Vec<u64>,
    tip: Vec<f32>,
    bloom_tip: Vec<Vec<f32>>,
}

/// Made once, so that a box that changes its size gets its new light right away
fn ramps(on_dark: bool) -> &'static Ramps {
    static READY: [OnceLock<Ramps>; 2] = [OnceLock::new(), OnceLock::new()];
    READY[on_dark as usize].get_or_init(|| {
        let look = if on_dark { &ON_DARK } else { &ON_LIGHT };
        let beam = ramp(BEAM);
        Ramps {
            beam_fixed: beam.iter().map(|v| (v * 256.0).round() as u64).collect(),
            beam,
            tip: ramp(look.tip),
            bloom_tip: (0..SOFTEST).map(|level| softened(&ramp(look.bloom_tip), level)).collect(),
        }
    })
}

/// Everything that does not change between two frames
pub struct Painter {
    glow: Vec<Glow>,
    line: Vec<Line>,
    look: &'static Look,
    ramps: &'static Ramps,
    white_tip: bool,
    drift: f32,
    frame: usize,
}

impl Painter {
    pub fn new(
        width: usize,
        height: usize,
        scale: f32,
        radius: f32,
        tint: Option<[u8; 3]>,
        on_dark: bool,
    ) -> Self {
        let look = if on_dark { &ON_DARK } else { &ON_LIGHT };
        let (w, h) = (width as f32, height as f32);
        let radius = radius.min(h / 2.0).min(w / 2.0);
        let depth = GLOW_DEPTH * scale;
        let colors: Vec<[f32; 3]> = SPOTS
            .iter()
            .zip(HUE_SHIFT)
            .map(|(spot, shift)| match tint {
                Some(tint) => tinted(tint, on_dark, shift),
                None => spot.3.map(|c| c as f32 / 255.0),
            })
            .collect();
        // The first spot lies on top
        let spots_at = |px: f32, py: f32, in_glow: bool, strength: f32| {
            let mut out = [0.0f32; 4];
            for (spot, color) in SPOTS.iter().zip(&colors) {
                let [rx, ry] = if in_glow { spot.2 } else { spot.1 };
                let dx = (px - w * spot.0[0] / 100.0) / (rx * scale);
                let dy = (py - h * spot.0[1] / 100.0) / (ry * scale);
                if dx.abs() >= 1.0 || dy.abs() >= 1.0 {
                    continue;
                }
                let here = (1.0 - dx.hypot(dy)).max(0.0) * strength * (1.0 - out[3]);
                for (sum, c) in out.iter_mut().zip(color) {
                    *sum += c * here;
                }
                out[3] += here;
            }
            out
        };

        let (mut glow, mut line) = (Vec::new(), Vec::new());
        let reach = (depth.max(radius) + 1.0) as usize;
        for y in 0..height {
            let near_edge = y < reach || y + reach >= height || width <= 2 * reach;
            let (left, right) = if near_edge { (width, width) } else { (reach, width - reach) };
            for x in (0..left).chain(right..width) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                // Distance to the edge of the rounded box, positive inside
                let qx = (px - w / 2.0).abs() - w / 2.0 + radius;
                let qy = (py - h / 2.0).abs() - h / 2.0 + radius;
                let inside = radius - qx.max(0.0).hypot(qy.max(0.0)) - qx.max(qy).min(0.0);
                let cover = (inside + 0.5).clamp(0.0, 1.0);
                if cover == 0.0 {
                    continue;
                }
                let index = (y * width + x) as u32;
                let direction = (direction(px - w / 2.0, py - h / 2.0) * STEPS as f32) as u32;

                let (across, along) = (fade(py, h, depth), fade(px, w, depth));
                let strength = cover * look.glow * (across + along * (1.0 - across));
                let mut color = spots_at(px, py, true, GLOW_ALPHA);
                // inset 0 0 9px 1px: a soft rim of white or black over the colors
                let rim = look.rim / (1.0 + (1.702 * (inside / scale - 1.0) / 4.5).exp());
                for (i, part) in color.iter_mut().enumerate() {
                    *part = *part * (1.0 - rim) + if i == 3 || on_dark { rim } else { 0.0 };
                }
                if color[3] * strength * 255.0 > 0.1 {
                    let noise = (52.982_918 * (0.067_110_56 * px + 0.005_837_15 * py).fract()).fract();
                    glow.push(Glow {
                        index,
                        direction,
                        red_blue: 0,
                        alpha_green: 0,
                        dither: (noise * 65535.0) as u64 * 0x1_0000_0001,
                        color: color.map(|part| part * strength),
                    });
                }
                let on_line = cover * (scale.max(1.0) - inside + 0.5).clamp(0.0, 1.0);
                if on_line > 0.0 {
                    let color = spots_at(px, py, false, 1.0);
                    // How many px the beam moves here within one turn
                    let (dx, dy) = ((px - w / 2.0).abs(), (py - h / 2.0).abs());
                    let to_side = if w / 2.0 - dx < h / 2.0 - dy { w / 2.0 } else { h / 2.0 };
                    let way = TAU * (dx * dx + dy * dy) / to_side;
                    let soft = (8.0 * scale / way / 0.001).log2().round().clamp(0.0, (SOFTEST - 1) as f32);
                    line.push(Line {
                        index,
                        direction,
                        soft: soft as usize,
                        cover: on_line,
                        color,
                        shown: [0.0; 4],
                    });
                }
            }
        }

        let mut painter = Self {
            glow,
            line,
            look,
            ramps: ramps(on_dark),
            white_tip: on_dark,
            drift: if tint.is_some() { 8.0 } else { 30.0 },
            frame: 0,
        };
        painter.recolor(0.0, 0, 1);
        painter
    }

    /// The hue drifts from one side to the other within 6 s and back. Every call treats one of
    /// `of` shares of the pixels.
    fn recolor(&mut self, seconds: f32, share: usize, of: usize) {
        let way = (seconds / 6.0) % 2.0;
        let way = ease(if way <= 1.0 { way } else { 2.0 - way }, EASE_IN_OUT);
        let filter = color_filter(self.drift * (2.0 * way - 1.0), self.look.saturation);
        let range = |len: usize| len * share / of..len * (share + 1) / of;
        let part = range(self.glow.len());
        for p in &mut self.glow[part] {
            let [r, g, b, a] = filtered(&filter, p.color).map(|v| (v * 65280.0) as u64);
            p.red_blue = r << 32 | b;
            p.alpha_green = a << 32 | g;
        }
        let part = range(self.line.len());
        for p in &mut self.line[part] {
            p.shown = filtered(&filter, p.color);
        }
    }

    /// `turn` is the direction of the beam in `STEPS`. None shows all colors, for people who
    /// switched off animations in Windows.
    pub fn paint(&mut self, seconds: f32, turn: Option<usize>, out: &mut [u32]) {
        self.frame += 1;
        self.recolor(seconds, self.frame % DRIFT_FRAMES, DRIFT_FRAMES);
        let back = turn.map_or(0, |turn| STEPS - (turn & MASK)) as u32;
        for p in &self.glow {
            let beam = if turn.is_some() {
                self.ramps.beam_fixed[(p.direction + back) as usize & MASK]
            } else {
                256
            };
            let red_blue = p.red_blue * beam + p.dither >> 16;
            let alpha_green = p.alpha_green * beam + p.dither >> 16;
            out[p.index as usize] = ((alpha_green >> 32 & 255) << 24
                | (red_blue >> 32 & 255) << 16
                | (alpha_green & 255) << 8
                | red_blue & 255) as u32;
        }
        let white = if self.white_tip { 1.0 } else { 0.0 };
        for p in &self.line {
            let at = (p.direction + back) as usize & MASK;
            let (beam, tip, bloom) = match turn {
                Some(_) => (self.ramps.beam[at], self.ramps.tip[at], self.ramps.bloom_tip[p.soft][at]),
                None => (1.0, 0.0, 0.0),
            };
            // A blur of 8 px leaves about half of the strength at the very edge
            let bloom = bloom * 0.53 * self.look.bloom * p.cover;
            let line = beam * self.look.line * p.cover;
            let [b, g, r, a] = out[p.index as usize].to_le_bytes();
            let under = 1.0 - line * (tip + p.shown[3] * (1.0 - tip));
            let blend = |below: u8, color: f32, tip_color: f32| {
                let line = line * (tip * tip_color + color * (1.0 - tip));
                let value = (below as f32 / 255.0 * under + line) * (1.0 - bloom) + bloom * tip_color;
                (value * 255.0 + 0.5) as u8
            };
            let alpha = blend(a, p.shown[3], 1.0);
            let part = |below, color| blend(below, color, white).min(alpha);
            let pixel = [part(b, p.shown[2]), part(g, p.shown[1]), part(r, p.shown[0]), alpha];
            out[p.index as usize] = u32::from_le_bytes(pixel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(w: usize, h: usize, tint: Option<[u8; 3]>, dark: bool, turn: Option<usize>) -> Vec<u32> {
        let mut out = vec![0; w * h];
        Painter::new(w, h, 1.5, 18.0, tint, dark).paint(0.4, turn, &mut out);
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
    fn stays_as_soft_as_the_original() {
        for (dark, most) in [(true, 135), (false, 95)] {
            for turn in [0, 300, 600, 900] {
                let strongest = frame(1153, 66, None, dark, Some(turn)).iter().map(|p| p >> 24).max();
                assert!(strongest.unwrap() <= most, "dark {dark}: {strongest:?}");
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
    fn timing_curves_match_css() {
        assert!((ease(0.5, EASE) - 0.8024).abs() < 0.001);
        assert!((ease(0.5, EASE_IN_OUT) - 0.5).abs() < 0.001);
        assert_eq!((ease(0.0, EASE), ease(1.0, EASE)), (0.0, 1.0));
    }

    #[test]
    fn chosen_colors_stay_visible() {
        assert!(tinted([255, 255, 255], false, 0.0)[0] < 0.63);
        assert!(tinted([0, 0, 0], true, 0.0)[0] > 0.35);
        let [r, _, b] = tinted([59, 130, 246], true, 0.0);
        assert!(b > r);
        assert_eq!(parse_color("#3b82f6"), Some([59, 130, 246]));
        assert_eq!(parse_color("colorful"), None);
        assert_eq!(parse_color("#12"), None);
        assert_eq!(parse_color("#+12345"), None);
    }
}
