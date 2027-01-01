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

    #[test]
    fn says_so_when_there_is_no_line() {
        let text = RECT { left: 60, top: 55, right: 340, bottom: 110 };
        let blank = Picture { pixels: vec![WHITE; 400 * 200], ..chat_box() };
        assert_eq!(blank.border(&text), (None, None));
    }
}
