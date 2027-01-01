//! Finds the border people see around an input box. Programs report only the text area or some
//! invisible layout box. The pixels stay in memory and are dropped right away.

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::*;

pub struct Picture {
    pub area: RECT,
    /// Blue, green, red, unused
    pixels: Vec<[u8; 4]>,
}

impl Picture {
    pub fn take(area: RECT) -> Option<Self> {
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        if w < 1 || h < 1 {
            return None;
        }
        let mut pixels = vec![[0u8; 4]; (w * h) as usize];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top row first
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, w, h);
            let previous = SelectObject(dc, bitmap);
            let copied = BitBlt(dc, 0, 0, w, h, screen, area.left, area.top, SRCCOPY).is_ok();
            SelectObject(dc, previous);
            let rows = GetDIBits(dc, bitmap, 0, h as u32, Some(pixels.as_mut_ptr() as _), &mut info, DIB_RGB_COLORS);
            let _ = DeleteObject(bitmap);
            let _ = DeleteDC(dc);
            ReleaseDC(None, screen);
            (copied && rows == h).then_some(Self { area, pixels })
        }
    }

    fn at(&self, x: i32, y: i32) -> [u8; 4] {
        let w = self.area.right - self.area.left;
        self.pixels[((y - self.area.top) * w + x - self.area.left) as usize]
    }

    /// The color most of the inside has, which is the background of the box
    fn background(&self, inside: &RECT) -> [u8; 3] {
        let mut counts = std::collections::HashMap::new();
        for y in (inside.top..inside.bottom).step_by(3) {
            for x in (inside.left..inside.right).step_by(5) {
                let [b, g, r, _] = self.at(x, y);
                *counts.entry([b, g, r]).or_insert(0u32) += 1;
            }
        }
        counts.into_iter().max_by_key(|&(_, n)| n).map_or([255; 3], |(color, _)| color)
    }

    pub fn is_dark(&self, inside: &RECT) -> bool {
        let [b, g, r] = self.background(inside).map(u32::from);
        r * 299 + g * 587 + b * 114 < 128_000
    }

    /// Top and bottom of the visible box around `inside`: the first rows above and below where the
    /// background of the box ends over almost the whole width. Icons and words cover only a part
    /// of a row, so they do not count.
    pub fn border(&self, inside: &RECT) -> (Option<i32>, Option<i32>) {
        let background = self.background(inside);
        let ends = |y: i32| {
            let (mut same, mut all) = (0, 0);
            for x in (inside.left..inside.right).step_by(2) {
                let pixel = self.at(x, y);
                all += 1;
                same += (0..3).all(|i| pixel[i].abs_diff(background[i]) <= 2) as i32;
            }
            same * 100 <= all * 15
        };
        (
            (self.area.top..inside.top).rev().find(|&y| ends(y)),
            (inside.bottom..self.area.bottom).find(|&y| ends(y)).map(|y| y + 1),
        )
    }
}

/// Where a row of pixels, seen from outside, reaches the line around a box
struct Edge {
    /// In pixels from the start, with the part of a pixel that is covered only a little
    at: f32,
    /// How much the color changes there
    step: i32,
}

/// The first clear change of color. A shadow changes too slowly to be taken for the line.
fn first_edge(row: &[[u8; 4]], at_least: i32) -> Option<Edge> {
    let change = |a: usize, b: usize| (0..3).map(|c| row[a][c].abs_diff(row[b][c]) as i32).max();
    let steps: Vec<i32> = (1..row.len()).filter_map(|i| change(i - 1, i)).collect();
    let strongest = *steps.iter().max()?;
    let enough = at_least.max(strongest * 2 / 5).max(4);
    let first = steps.iter().position(|&s| s >= enough)? + 1;
    // A pixel at the edge is often covered in part and only the next one shows the full color
    let full = if first + 1 < row.len() { change(first - 1, first + 1)? } else { 0 };
    let covered = steps[first - 1] as f32 / full.max(steps[first - 1]) as f32;
    Some(Edge { at: first as f32 + 1.0 - covered, step: strongest })
}

impl Picture {
    fn row(&self, x: i32, y: i32, step: (i32, i32), count: i32) -> Option<Vec<[u8; 4]>> {
        let (end_x, end_y) = (x + step.0 * (count - 1), y + step.1 * (count - 1));
        let inside = |x: i32, y: i32| {
            x >= self.area.left && x < self.area.right && y >= self.area.top && y < self.area.bottom
        };
        (count > 2 && inside(x, y) && inside(end_x, end_y))
            .then(|| (0..count).map(|i| self.at(x + step.0 * i, y + step.1 * i)).collect())
    }

    /// The box with the line people see around it, and how round its corners are. `frame` may be
    /// a few pixels off, because many programs draw the line outside of the box they report.
    pub fn outline(&self, frame: RECT, scale: f32) -> (RECT, Option<f32>) {
        let near = (4.0 * scale) as i32;
        let (w, h) = (frame.right - frame.left, frame.bottom - frame.top);
        // Seen from outside, in the middle of each side, where no corner is in the way
        let side = |x: i32, y: i32, step: (i32, i32)| {
            let edge = first_edge(&self.row(x - step.0 * near, y - step.1 * near, step, near * 2)?, 0)?;
            Some((edge.at - near as f32, edge.step))
        };
        let (middle_x, middle_y) = (frame.left + w / 2, frame.top + h / 2);
        let sides = [
            side(frame.left, middle_y, (1, 0)),
            side(middle_x, frame.top, (0, 1)),
            side(frame.right - 1, middle_y, (-1, 0)),
            side(middle_x, frame.bottom - 1, (0, -1)),
        ];
        let moved = |side: Option<(f32, i32)>| side.map_or(0, |(at, _)| at.floor() as i32);
        let rect = RECT {
            left: frame.left + moved(sides[0]),
            top: frame.top + moved(sides[1]),
            right: frame.right - moved(sides[2]),
            bottom: frame.bottom - moved(sides[3]),
        };
        let Some(line) = sides.iter().flatten().map(|&(_, step)| step).min() else {
            return (rect, None);
        };

        let most = ((rect.right - rect.left).min(rect.bottom - rect.top) / 2).max(1);
        let before = 3;
        let mut corners = Vec::new();
        for (x, step_x) in [(rect.left, 1), (rect.right - 1, -1)] {
            for (y, step_y) in [(rect.top, 1), (rect.bottom - 1, -1)] {
                let start = (x - step_x * before, y - step_y * before);
                let row = self.row(start.0, start.1, (step_x, step_y), before + most * 3 / 10 + 4);
                let edge = row.and_then(|row| first_edge(&row, line * 3 / 10));
                corners.extend(edge.map(|e| (e.at - before as f32).max(0.0)));
            }
        }
        corners.sort_by(f32::total_cmp);
        // On the diagonal, a round corner starts 1 - 1/sqrt(2) of its radius away from a square one
        let radius = (corners.len() >= 2)
            .then(|| (corners[corners.len() / 2] / 0.293).clamp(2.0, most as f32));
        (rect, radius)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: [u8; 4] = [255, 255, 255, 0];
    const LINE: [u8; 4] = [225, 225, 225, 0];
    const INK: [u8; 4] = [20, 20, 20, 0];

    /// A box with a thin line around it on the same white, words inside and a row of buttons below
    fn chat_box() -> Picture {
        let (w, h) = (400, 200);
        let mut pixels = vec![WHITE; w * h];
        for y in 40..=160 {
            for x in 50..=350 {
                let line = y == 40 || y == 160 || x == 50 || x == 350;
                let word = (60..75).contains(&y) && (70..140).contains(&x) && x % 3 == 0;
                let button = (125..150).contains(&y) && (300..340).contains(&x);
                pixels[y * w + x] = if line { LINE } else if word || button { INK } else { WHITE };
            }
        }
        Picture { area: RECT { left: 0, top: 0, right: 400, bottom: 200 }, pixels }
    }

    #[test]
    fn finds_the_line_and_skips_words_and_buttons() {
        let text = RECT { left: 60, top: 55, right: 340, bottom: 110 };
        assert_eq!(chat_box().border(&text), (Some(40), Some(161)));
        assert!(!chat_box().is_dark(&text));
    }

    /// A white box with a thin gray line just outside of it and a soft shadow, like in Claude
    fn round_box(radius: f32, left: f32, line: u8) -> Picture {
        let mut pixels = vec![WHITE; 400 * 200];
        for y in 0..200 {
            for x in 0..400 {
                let (px, py) = (x as f32 + 0.5 - 200.0 - left, y as f32 + 0.5 - 100.0);
                let (qx, qy) = (px.abs() - 150.0 + radius, py.abs() - 33.0 + radius);
                let outside = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius;
                let shadow = 255.0 - (8.0 - outside.max(0.0) * 0.5).max(0.0);
                let on_line = (outside + 0.5).clamp(0.0, 1.0) * (1.5 - outside + 0.5).clamp(0.0, 1.0);
                let base = if outside > 1.0 { shadow } else { 255.0 };
                let value = (base + (line as f32 - base) * on_line).round() as u8;
                pixels[y * 400 + x] = [value, value, value, 0];
            }
        }
        Picture { area: RECT { left: 0, top: 0, right: 400, bottom: 200 }, pixels }
    }

    #[test]
    fn measures_the_line_and_its_corners() {
        for line in [217, 200, 90] {
            for radius in [0.0f32, 9.0, 18.0, 24.0, 33.0] {
                for off in [0, 1] {
                    let frame = RECT { left: 50 + off, top: 67, right: 350, bottom: 133 - off };
                    let (rect, measured) = round_box(radius, 0.0, line).outline(frame, 1.5);
                    assert_eq!((rect.left, rect.top, rect.right, rect.bottom), (48, 65, 352, 135), "{radius} {line}");
                    // The outer side of the line is 1.5 px further out
                    let expected = if radius == 0.0 { 2.0 } else { radius + 1.5 };
                    let measured = measured.unwrap();
                    assert!((measured - expected).abs() <= 2.5, "line {line}, {expected}: {measured}");
                }
            }
        }
    }

    #[test]
    fn keeps_the_frame_when_nothing_is_visible() {
        let frame = RECT { left: 50, top: 67, right: 350, bottom: 133 };
        let blank = Picture { pixels: vec![WHITE; 400 * 200], ..chat_box() };
        assert_eq!(blank.outline(frame, 1.5), (frame, None));
    }

    #[test]
    fn says_so_when_there_is_no_line() {
        let text = RECT { left: 60, top: 55, right: 340, bottom: 110 };
        let blank = Picture { pixels: vec![WHITE; 400 * 200], ..chat_box() };
        assert_eq!(blank.border(&text), (None, None));
    }
}
