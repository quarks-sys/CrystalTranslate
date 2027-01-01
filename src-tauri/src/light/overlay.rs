//! The window of the light: layered, click-through, never active, and gone when the light ends.

use super::paint::{ease, Painter, EASE, STEPS};
use super::screen::{Fit, Picture, Shown};
use super::{place, FINISHED, PREPARED, WANTED};
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const TURN: Duration = Duration::from_millis(1960);
/// A quick answer lets the light go out as soon as it has come up. The translation never waits for
/// it. Same times as in our own windows.
const MIN_SHOW: Duration = Duration::from_millis(600);
const FADE_IN: Duration = Duration::from_millis(600);
const FADE_OUT: Duration = Duration::from_millis(800);
const FRAME: Duration = Duration::from_millis(16);
/// The translation has just been pasted and the box is about to change its height
const BUSY_FRAME: Duration = Duration::from_millis(8);
/// How long to look for a box that is not where it was
const GIVE_UP: Duration = Duration::from_millis(300);
/// Slower than every time limit of a translation, in case something goes wrong
const MAX_SHOW: Duration = Duration::from_secs(60);

unsafe extern "system" fn window_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, w, l)
}

/// Memory bitmap that Windows blends onto the screen
struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    pixels: *mut u32,
    size: SIZE,
}

impl Canvas {
    unsafe fn new(size: SIZE) -> Option<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.cx,
                biHeight: -size.cy, // top row first
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            return None;
        };
        let previous = SelectObject(dc, bitmap);
        Some(Self { dc, bitmap, previous, pixels: bits as *mut u32, size })
    }

    fn pixels(&mut self) -> &mut [u32] {
        // The bitmap has 4 bytes for each pixel and lives as long as the canvas
        unsafe { std::slice::from_raw_parts_mut(self.pixels, (self.size.cx * self.size.cy) as usize) }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteObject(self.bitmap);
            let _ = DeleteDC(self.dc);
        }
    }
}

struct Window(HWND);

impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

unsafe fn create_window(rect: &RECT) -> Option<Window> {
    static CLASS: std::sync::Once = std::sync::Once::new();
    CLASS.call_once(|| {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            lpszClassName: w!("CrystalLight"),
            ..Default::default()
        });
    });
    let (width, height) = place::size(rect);
    CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        w!("CrystalLight"),
        w!(""),
        WS_POPUP,
        rect.left,
        rect.top,
        width,
        height,
        None,
        None,
        None,
        None,
    )
    .ok()
    .map(Window)
}

fn beam_at(elapsed: Duration) -> usize {
    (elapsed.as_secs_f32() / TURN.as_secs_f32() * STEPS as f32) as usize % STEPS
}

fn opacity_at(elapsed: Duration, leaving: Option<Duration>) -> f32 {
    let part = |t: Duration, all: Duration| ease(t.as_secs_f32() / all.as_secs_f32(), EASE);
    part(elapsed, FADE_IN) * (1.0 - leaving.map_or(0.0, |t| part(t, FADE_OUT)))
}

fn animations_enabled() -> bool {
    let mut on = windows::Win32::Foundation::BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut on as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    on.as_bool()
}

fn window_rect(hwnd: HWND) -> RECT {
    let mut rect = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut rect);
    }
    rect
}

pub fn run(hwnd: isize, tint: Option<[u8; 3]>, state: &AtomicU8, is_latest: impl Fn() -> bool) {
    let target = HWND(hwnd as *mut _);
    let asked = Instant::now();
    let found_in = window_rect(target);
    wait_for_the_last_light();
    let Some(place) = place::find(target) else {
        eprintln!("[light] no input box found");
        return;
    };
    let (width, height) = place::size(&place.rect);
    eprintln!("[light] {width}x{height}, found after {} ms", asked.elapsed().as_millis());
    while state.load(Ordering::SeqCst) == PREPARED {
        if asked.elapsed() > Duration::from_secs(5) {
            return;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    // A slow program answered only after the translation was done: too late to make sense
    let state_now = state.load(Ordering::SeqCst);
    let too_late = state_now == FINISHED && asked.elapsed() > Duration::from_millis(900);
    if !matches!(state_now, WANTED | FINISHED) || too_late {
        return;
    }
    unsafe { play(target, found_in, place, tint, state, is_latest) };
}

/// The light for one size of the box
struct Scene {
    rect: RECT,
    painter: Painter,
    canvas: Canvas,
}

impl Scene {
    unsafe fn new(place: &place::Place, tint: Option<[u8; 3]>) -> Option<Self> {
        let (w, h) = place::size(&place.rect);
        let canvas = Canvas::new(SIZE { cx: w, cy: h })?;
        let painter =
            Painter::new(w as usize, h as usize, place.scale, place.radius, tint, place.on_dark);
        Some(Self { rect: place.rect, painter, canvas })
    }

    /// Place, size and pixels change in one step, so nothing half-done is ever on the screen
    unsafe fn show(&self, window: &Window, opacity: u8) -> bool {
        let (at, origin) = (POINT { x: self.rect.left, y: self.rect.top }, POINT::default());
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: opacity,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        UpdateLayeredWindow(
            window.0,
            None,
            Some(&at),
            Some(&self.canvas.size),
            self.canvas.dc,
            Some(&origin),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        )
        .is_ok()
    }

    /// Where the box is now. Reading the screen takes a few ms however small the part is, so right
    /// after pasting the first look already includes a few more lines of text.
    fn follow(&mut self, place: &place::Place, window: &RECT, opacity: u8, busy: bool) -> Fit {
        let Some(looks) = &place.looks else { return Fit::Same };
        let shown = Shown {
            rect: self.rect,
            pixels: self.canvas.pixels(),
            opacity: opacity as f32 / 255.0,
        };
        let css = |px: f32| (px * place.scale) as i32;
        let mut fit = Fit::Same;
        for (step, reach) in [if busy { css(110.0) } else { 3 }, css(400.0)].into_iter().enumerate() {
            let Some(picture) = Picture::take(place::around(&place.rect, 3, reach, window)) else {
                return Fit::Lost;
            };
            fit = picture.refit(place.rect, looks, Some(&shown));
            if fit == Fit::Same || step == 0 && busy && fit != Fit::Lost {
                break;
            }
        }
        fit
    }
}

/// One light at a time: the next one must not take the old light for a part of the box
static SHOWING: AtomicU8 = AtomicU8::new(0);

struct Showing;

impl Showing {
    fn begin() -> Self {
        SHOWING.fetch_add(1, Ordering::SeqCst);
        Self
    }
}

impl Drop for Showing {
    fn drop(&mut self) {
        SHOWING.fetch_sub(1, Ordering::SeqCst);
    }
}

fn wait_for_the_last_light() {
    let asked = Instant::now();
    while SHOWING.load(Ordering::SeqCst) > 0 && asked.elapsed() < Duration::from_millis(80) {
        std::thread::sleep(Duration::from_millis(4));
    }
}

unsafe fn play(
    target: HWND,
    found_in: RECT,
    mut place: place::Place,
    tint: Option<[u8; 3]>,
    state: &AtomicU8,
    is_latest: impl Fn() -> bool,
) {
    let (Some(window), Some(mut scene)) = (create_window(&place.rect), Scene::new(&place, tint)) else {
        return;
    };
    let _showing = Showing::begin();
    let animated = animations_enabled();
    let started = Instant::now();
    let mut leaving: Option<Instant> = None;
    let mut visible = false;
    let mut shown = 0u8;
    // The box went away or changed in a way that cannot be followed
    let mut lost: Option<Instant> = None;
    let mut back: Option<Instant> = None;

    loop {
        let frame_started = Instant::now();
        let elapsed = started.elapsed();
        // The box is somewhere else now, or belongs to a window in the background
        if GetForegroundWindow() != target || window_rect(target) != found_in || !is_latest() {
            return;
        }
        let waiting = state.load(Ordering::SeqCst) == WANTED && elapsed < MAX_SHOW;
        if leaving.is_none() && !waiting && elapsed >= MIN_SHOW {
            leaving = Some(frame_started);
        }
        let leaving_for = leaving.map(|since| since.elapsed());
        if leaving_for.is_some_and(|t| t >= FADE_OUT) {
            return;
        }

        if let Some(since) = lost {
            if since.elapsed() > GIVE_UP {
                return;
            }
            // Measured without the light, which has been gone for a frame
            if let Some(found) = place::find_again(target) {
                let Some(new) = Scene::new(&found, tint) else { return };
                (place, scene) = (found, new);
                (lost, back) = (None, Some(Instant::now()));
            }
        } else if visible {
            match scene.follow(&place, &found_in, shown, !waiting) {
                Fit::Same => {}
                Fit::Resized(rect) => {
                    // Off the old place at once, the new light takes some ms to draw
                    scene.show(&window, 0);
                    place.rect = rect;
                    let Some(new) = Scene::new(&place, tint) else { return };
                    scene = new;
                    let (w, h) = place::size(&rect);
                    eprintln!("[light] follows to {w}x{h}");
                }
                Fit::Lost if leaving.is_some() => return,
                Fit::Lost => {
                    lost = Some(frame_started);
                    eprintln!("[light] box lost");
                }
            }
        }

        let mut opacity = if lost.is_some() { 0.0 } else { opacity_at(elapsed, leaving_for) };
        if let Some(since) = back {
            opacity *= (since.elapsed().as_secs_f32() / 0.15).min(1.0);
        }
        let turn = animated.then(|| beam_at(elapsed));
        scene.painter.paint(elapsed.as_secs_f32(), turn, scene.canvas.pixels());
        shown = (opacity * 255.0) as u8;
        if !scene.show(&window, shown) {
            return;
        }
        if !visible {
            let _ = ShowWindow(window.0, SW_SHOWNOACTIVATE);
            visible = true;
        }

        let mut message = MSG::default();
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&message);
        }
        let pace = if waiting { FRAME } else { BUSY_FRAME };
        std::thread::sleep(pace.saturating_sub(frame_started.elapsed()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_comes_up_and_dies_away_smoothly() {
        let ms = Duration::from_millis;
        assert_eq!(opacity_at(ms(0), None), 0.0);
        assert!((opacity_at(ms(600), None) - 1.0).abs() < 0.001);
        let mut last = 1.0;
        for t in (0..=800).step_by(16) {
            let now = opacity_at(ms(700 + t), Some(ms(t)));
            assert!(now <= last && last - now < 0.05, "no jump at {t} ms");
            last = now;
        }
        assert!(last < 0.01);
    }
}
