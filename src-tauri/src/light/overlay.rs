//! The window of the light: layered, click-through, never active, and gone when the light ends.

use super::paint::{Painter, STEPS};
use super::{place, FINISHED, PREPARED, WANTED};
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const TURN: Duration = Duration::from_millis(1960);
/// With the fade-out this makes one full turn, like the light in our own windows
const MIN_SHOW: Duration = Duration::from_millis(1500);
const FADE_IN: Duration = Duration::from_millis(150);
const FADE_OUT: Duration = Duration::from_millis(500);
const FRAME: Duration = Duration::from_millis(16);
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

/// The other program may be dark while we are light, so look at what is behind the light.
/// Only the brightness of a few pixels is used.
unsafe fn is_dark_behind(rect: &RECT) -> bool {
    let screen = GetDC(None);
    let (width, height) = place::size(rect);
    let (mut dark, mut seen) = (0, 0);
    for (x, y) in [(20, 50), (50, 20), (80, 50), (50, 80), (95, 80)] {
        let color = GetPixel(screen, rect.left + width * x / 100, rect.top + height * y / 100).0;
        if color != CLR_INVALID {
            let [r, g, b, _] = color.to_le_bytes().map(u32::from);
            seen += 1;
            dark += (r * 299 + g * 587 + b * 114 < 128_000) as i32;
        }
    }
    ReleaseDC(None, screen);
    dark * 2 > seen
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
    let Some(place) = place::find(target) else { return };
    while state.load(Ordering::SeqCst) == PREPARED {
        if asked.elapsed() > Duration::from_secs(5) {
            return;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    // A slow program answered only after the translation was done: too late to make sense
    let state_now = state.load(Ordering::SeqCst);
    let too_late = state_now == FINISHED && asked.elapsed() > Duration::from_millis(1500);
    if !matches!(state_now, WANTED | FINISHED) || too_late {
        return;
    }
    unsafe { play(target, found_in, &place, tint, state, is_latest) };
}

unsafe fn play(
    target: HWND,
    found_in: RECT,
    place: &place::Place,
    tint: Option<[u8; 3]>,
    state: &AtomicU8,
    is_latest: impl Fn() -> bool,
) {
    let (width, height) = place::size(&place.rect);
    let size = SIZE { cx: width, cy: height };
    let painter =
        Painter::new(width as usize, height as usize, place.scale, tint, is_dark_behind(&place.rect));
    let (Some(mut canvas), Some(window)) = (Canvas::new(size), create_window(&place.rect)) else {
        return;
    };
    let animated = animations_enabled();
    let (at, origin) = (POINT { x: place.rect.left, y: place.rect.top }, POINT::default());
    let started = Instant::now();
    let mut leaving: Option<Instant> = None;
    let mut visible = false;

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
        let mut opacity = (elapsed.as_secs_f32() / FADE_IN.as_secs_f32()).min(1.0);
        if let Some(since) = leaving {
            opacity *= 1.0 - since.elapsed().as_secs_f32() / FADE_OUT.as_secs_f32();
            if opacity <= 0.0 {
                return;
            }
        }

        let turn = animated
            .then(|| (elapsed.as_secs_f32() / TURN.as_secs_f32() * STEPS as f32) as usize % STEPS);
        painter.paint(turn, canvas.pixels());
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (opacity * 255.0) as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let drawn = UpdateLayeredWindow(
            window.0,
            None,
            Some(&at),
            Some(&size),
            canvas.dc,
            Some(&origin),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        if drawn.is_err() {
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
        std::thread::sleep(FRAME.saturating_sub(frame_started.elapsed()));
    }
}
