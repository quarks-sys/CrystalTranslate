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
    // The line is often spread over two pixels, so each of them changes much less than the whole
    let enough = at_least.max(strongest / 4).max(4);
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
        // The line seldom starts exactly with a pixel, and the corner is measured from the line
        let part = |side: usize| sides[side].map_or(0.0, |(at, _)| at - at.floor());
        for (x, step_x, part_x) in [(rect.left, 1, part(0)), (rect.right - 1, -1, part(2))] {
            for (y, step_y, part_y) in [(rect.top, 1, part(1)), (rect.bottom - 1, -1, part(3))] {
                let start = (x - step_x * before, y - step_y * before);
                let row = self.row(start.0, start.1, (step_x, step_y), before + most * 3 / 10 + 4);
                let edge = row.and_then(|row| first_edge(&row, line / 5));
                let off = before as f32 + (part_x + part_y) / 2.0;
                corners.extend(edge.map(|e| (e.at - off).max(0.0)));
            }
        }
        corners.sort_by(f32::total_cmp);
        // On the diagonal, a round corner starts 1 - 1/sqrt(2) of its radius away from a square one
        let radius = (corners.len() >= 2)
            // The two in the middle, so that one strange corner does not count
            .then(|| (corners[(corners.len() - 1) / 2] + corners[corners.len() / 2]) / 2.0)
            .map(|corner| (corner / 0.293).clamp(2.0, most as f32))
            // No chat box is rounder than this. Something inside of it was taken for the line.
            .filter(|&radius| radius <= 36.0 * scale);
        (rect, radius)
    }
}

fn distance(a: [u8; 3], b: [u8; 3]) -> u32 {
    (0..3).map(|i| a[i].abs_diff(b[i]) as u32).max().unwrap_or(0)
}

/// The line on one side of the box: how many pixels inside of the outline, and its color. Boxes
/// without a line have another color outside, which does just as well.
#[derive(Clone, Copy, Debug)]
struct Line {
    depth: i32,
    color: [u8; 3],
}

/// What the box looks like, to recognize it again while its text changes
#[derive(Clone, Debug)]
pub struct Looks {
    background: [u8; 3],
    top: Line,
    bottom: Line,
    left: Line,
    right: Line,
    radius: i32,
}

/// Our own light, which is on every picture of the screen and has to be taken off again
pub struct Shown<'a> {
    pub rect: RECT,
    pub pixels: &'a [u32],
    pub opacity: f32,
}

#[derive(Debug, PartialEq)]
pub enum Fit {
    Same,
    /// The text became longer or shorter
    Resized(RECT),
    Lost,
}

/// Seen through the light: the color that lies below it
fn below([b, g, r, _]: [u8; 4], light: u32, opacity: f32) -> [u8; 3] {
    if light == 0 {
        return [b, g, r];
    }
    let [lb, lg, lr, la] = light.to_le_bytes().map(|v| v as f32 * opacity);
    let left = 1.0 - la / 255.0;
    let part = |seen: u8, light: f32| ((seen as f32 - light) / left).round().clamp(0.0, 255.0) as u8;
    [part(b, lb), part(g, lg), part(r, lr)]
}

impl Picture {
    fn color(&self, x: i32, y: i32, shown: Option<&Shown>) -> [u8; 3] {
        let seen = self.at(x, y);
        let light = shown.filter(|s| {
            x >= s.rect.left && x < s.rect.right && y >= s.rect.top && y < s.rect.bottom
        });
        light.map_or([seen[0], seen[1], seen[2]], |s| {
            let index = (y - s.rect.top) * (s.rect.right - s.rect.left) + x - s.rect.left;
            below(seen, s.pixels[index as usize], s.opacity)
        })
    }

    /// Remember the box found by `outline`. None if it has no visible line.
    pub fn looks(&self, rect: RECT, radius: f32) -> Option<Looks> {
        let radius = radius.ceil() as i32;
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        if w < 2 * radius + 24 || h < 12 {
            return None;
        }
        let inner = RECT {
            left: rect.left + radius.max(4),
            top: rect.top + 4,
            right: rect.right - radius.max(4),
            bottom: rect.bottom - 4,
        };
        let background = self.background(&inner);
        // The strongest of the outermost pixels, as most of the side shows it
        let line = |point: &dyn Fn(i32, i32) -> (i32, i32), length: i32| {
            (-2..4)
                .filter_map(|depth| {
                    let mut colors: Vec<[u8; 3]> =
                        (0..length).step_by(3).map(|i| point(i, depth)).filter(|&(x, y)| self.has(x, y))
                            .map(|(x, y)| self.color(x, y, None)).collect();
                    colors.sort_unstable();
                    let color = *colors.get(colors.len() / 2)?;
                    Some(Line { depth, color })
                })
                .max_by_key(|line| distance(line.color, background))
                .filter(|line| distance(line.color, background) >= 6)
        };
        let across = inner.right - inner.left;
        // Only the middle of a side is straight
        let (from, tall) = (rect.top + h / 3, (h / 3).max(4));
        Some(Looks {
            background,
            top: line(&|i, d| (inner.left + i, rect.top + d), across)?,
            bottom: line(&|i, d| (inner.left + i, rect.bottom - 1 - d), across)?,
            left: line(&|i, d| (rect.left + d, from + i), tall)?,
            right: line(&|i, d| (rect.right - 1 - d, from + i), tall)?,
            radius,
        })
    }

    fn has(&self, x: i32, y: i32) -> bool {
        x >= self.area.left && x < self.area.right && y >= self.area.top && y < self.area.bottom
    }

    /// Whether the box is still where it was, compared with the picture of this moment
    pub fn refit(&self, rect: RECT, looks: &Looks, shown: Option<&Shown>) -> Fit {
        let margin = looks.radius.max(4);
        // Close to the color of the line, not just different from the background like black letters
        let like = |color: [u8; 3], line: &Line| {
            let off = distance(color, line.color);
            off < distance(color, looks.background)
                && off <= (distance(line.color, looks.background) * 3 / 4).max(6)
        };
        // Words, pictures and buttons cover only a part of a row
        let is_line = |y: i32, line: &Line| {
            let (mut hits, mut all) = (0, 0);
            for x in (rect.left + margin..rect.right - margin).step_by(4) {
                if !self.has(x, y) {
                    return false;
                }
                all += 1;
                hits += like(self.color(x, y, shown), line) as i32;
                if all == 24 && hits < 12 {
                    return false;
                }
            }
            all > 0 && hits * 100 >= all * 80
        };
        // The line can be a little blurred: take the outer row if it clearly has more of its color
        let nearest = |inner: i32, outer: i32, line: &Line| {
            let points = || (rect.left + margin..rect.right - margin).step_by(8);
            let off = |y: i32| -> u32 {
                points()
                    .map(|x| if self.has(x, y) { distance(self.color(x, y, shown), line.color) } else { 255 })
                    .sum()
            };
            if off(outer) + 5 * (points().count() as u32) < off(inner) { outer } else { inner }
        };
        let (old_top, old_bottom) = (rect.top + looks.top.depth, rect.bottom - 1 - looks.bottom.depth);
        let (top_there, bottom_there) = (is_line(old_top, &looks.top), is_line(old_bottom, &looks.bottom));
        let fitted = match (top_there, bottom_there) {
            (true, true) => rect,
            // Chat boxes stand on the lower edge and grow upwards, others grow downwards
            (false, true) => {
                let Some(y) = (self.area.top..old_bottom - 12).rev().find(|&y| is_line(y, &looks.top)) else {
                    return Fit::Lost;
                };
                RECT { top: nearest(y, y - 1, &looks.top) - looks.top.depth, ..rect }
            }
            (true, false) => {
                let Some(y) = (old_top + 12..self.area.bottom).find(|&y| is_line(y, &looks.bottom)) else {
                    return Fit::Lost;
                };
                RECT { bottom: nearest(y, y + 1, &looks.bottom) + 1 + looks.bottom.depth, ..rect }
            }
            (false, false) => return Fit::Lost,
        };
        let h = fitted.bottom - fitted.top;
        let side = |x: i32, line: &Line| {
            let rows = fitted.top + h / 3..fitted.top + h / 3 + (h / 3).max(4);
            let all = rows.len();
            rows.filter(|&y| self.has(x, y) && like(self.color(x, y, shown), line)).count() * 100 >= all * 60
        };
        if !side(fitted.left + looks.left.depth, &looks.left)
            || !side(fitted.right - 1 - looks.right.depth, &looks.right)
        {
            return Fit::Lost;
        }
        if fitted == rect { Fit::Same } else { Fit::Resized(fitted) }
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
    fn round_box(radius: f32, moved: f32, line: u8, half: f32) -> Picture {
        let mut pixels = vec![WHITE; 400 * 200];
        for y in 0..200 {
            for x in 0..400 {
                let (px, py) = (x as f32 + 0.5 - 200.0 - moved, y as f32 + 0.5 - 100.0 - moved);
                let (qx, qy) = (px.abs() - 150.0 + radius, py.abs() - half + radius);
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
        for line in [221, 217, 200, 90] {
            for radius in [0.0f32, 9.0, 18.0, 24.0, 33.0] {
                for (half, moved) in [(33.0f32, 0.0f32), (33.0, 0.3), (33.0, 0.5), (80.0, 0.0), (80.0, 0.3), (80.0, 0.7)] {
                    let (top, bottom) = (100 - half as i32, 100 + half as i32);
                    let frame = RECT { left: 50, top, right: 350, bottom };
                    let (rect, measured) = round_box(radius, moved, line, half).outline(frame, 1.5);
                    let what = format!("line {line}, radius {radius}, half {half}, moved {moved}: {rect:?} {measured:?}");
                    // The line is 1.5 px wide and lies just outside of the frame
                    let off = [rect.left - 50, rect.top - top, 350 - rect.right, bottom - rect.bottom];
                    assert!(off.iter().all(|o| (-3..=0).contains(o)), "{what}");
                    let expected = if radius == 0.0 { 2.0 } else { radius + 1.5 };
                    assert!((measured.unwrap() - expected).abs() <= 2.0, "{what}");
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

    /// Gray line, soft corners, words, a picture and buttons, on any height
    fn box_at(top: i32, bottom: i32, left: i32, dark: bool) -> Picture {
        let (ground, line, ink) = if dark { (29u8, 48u8, 230u8) } else { (255, 217, 20) };
        let mut pixels = vec![[0u8; 4]; 400 * 200];
        for y in 0..200i32 {
            for x in 0..400i32 {
                let (w, h) = ((370 - left) as f32, (bottom - top) as f32);
                let qx = (x as f32 + 0.5 - left as f32 - w / 2.0).abs() - w / 2.0 + 14.0;
                let qy = (y as f32 + 0.5 - top as f32 - h / 2.0).abs() - h / 2.0 + 14.0;
                let inside = 14.0 - qx.max(0.0).hypot(qy.max(0.0)) - qx.max(qy).min(0.0);
                let word = inside > 8.0 && (y - top) % 16 < 9 && x % 4 == 0 && x < 300;
                let button = inside > 6.0 && y > bottom - 26 && x > 330;
                let photo = inside > 6.0 && bottom - top > 90 && y < top + 45 && x < 120;
                let value = match inside {
                    i if i <= 0.0 => if dark { 17 } else { 250 },
                    i if i <= 2.0 => line,
                    _ if word || button || photo => ink,
                    _ => ground,
                };
                pixels[(y * 400 + x) as usize] = [value, value, value, 0];
            }
        }
        Picture { area: RECT { left: 0, top: 0, right: 400, bottom: 200 }, pixels }
    }

    /// Lay our light over a picture, like Windows does
    fn lit(mut picture: Picture, rect: RECT, dark: bool, turn: usize, opacity: f32) -> (Picture, Vec<u32>) {
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        let mut light = vec![0u32; (w * h) as usize];
        crate::light::paint::Painter::new(w as usize, h as usize, 1.5, 14.0, None, dark)
            .paint(0.5, Some(turn), &mut light);
        for y in 0..h {
            for x in 0..w {
                let over = light[(y * w + x) as usize].to_le_bytes().map(|v| v as f32 * opacity);
                let at = ((y + rect.top) * 400 + x + rect.left) as usize;
                for i in 0..3 {
                    let below = picture.pixels[at][i] as f32;
                    picture.pixels[at][i] = (over[i] + below * (1.0 - over[3] / 255.0)).round() as u8;
                }
            }
        }
        (picture, light)
    }

    #[test]
    fn follows_the_box_through_its_own_light() {
        for dark in [false, true] {
            let old = RECT { left: 30, top: 80, right: 370, bottom: 170 };
            let looks = box_at(80, 170, 30, dark).looks(old, 14.0).expect("has a line");
            for turn in [0, 200, 400, 600, 800, 1000] {
                for opacity in [0.1, 0.5, 1.0] {
                    let see = |top, bottom, left| {
                        // The box has changed, the light is still where it was
                        let (picture, light) = lit(box_at(top, bottom, left, dark), old, dark, turn, opacity);
                        picture.refit(old, &looks, Some(&Shown { rect: old, pixels: &light, opacity }))
                    };
                    let what = format!("dark {dark}, turn {turn}, opacity {opacity}");
                    assert_eq!(see(80, 170, 30), Fit::Same, "{what}");
                    for top in [20, 49, 78, 83, 111, 130] {
                        assert_eq!(see(top, 170, 30), Fit::Resized(RECT { top, ..old }), "{what}, top {top}");
                    }
                    for bottom in [120, 139, 167, 172, 190] {
                        assert_eq!(see(80, bottom, 30), Fit::Resized(RECT { bottom, ..old }), "{what}, bottom {bottom}");
                    }
                    assert_eq!(see(80, 170, 60), Fit::Lost, "{what}, sidebar");
                    assert_eq!(see(50, 140, 30), Fit::Lost, "{what}, scrolled");
                }
            }
        }
    }

    #[test]
    fn a_box_that_is_gone_is_lost() {
        let old = RECT { left: 30, top: 80, right: 370, bottom: 170 };
        let looks = box_at(80, 170, 30, false).looks(old, 14.0).unwrap();
        let empty = Picture { pixels: vec![WHITE; 400 * 200], ..chat_box() };
        assert_eq!(empty.refit(old, &looks, None), Fit::Lost);
        assert!(empty.looks(old, 14.0).is_none(), "no line, nothing to follow");
    }
}
