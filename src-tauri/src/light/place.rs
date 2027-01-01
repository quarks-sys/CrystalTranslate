//! Where to draw the light: around the whole input box as people see it, or nowhere.

use super::screen::{Fit, Looks, Picture};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, UIA_DocumentControlTypeId,
    UIA_EditControlTypeId,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetGUIThreadInfo, GetWindowRect, GetWindowThreadProcessId, GUITHREADINFO,
};

/// Claude and other programs built on a browser can take a while until they tell where the input
/// box is, above all the first time. The box stays the same, so a late answer is still right.
const PATIENCE: Duration = Duration::from_millis(1200);

pub struct Place {
    pub rect: RECT,
    pub scale: f32,
    pub radius: f32,
    /// The other program may be dark while we are light
    pub on_dark: bool,
    /// To follow the box while it changes. None if there is no line around it.
    pub looks: Option<Looks>,
}

/// The part of the screen to look at, never beyond the program
pub fn around(rect: &RECT, x: i32, y: i32, window: &RECT) -> RECT {
    overlap(grow(*rect, x, y), *window)
}

pub fn size(r: &RECT) -> (i32, i32) {
    (r.right - r.left, r.bottom - r.top)
}

fn grow(r: RECT, x: i32, y: i32) -> RECT {
    RECT { left: r.left - x, top: r.top - y, right: r.right + x, bottom: r.bottom + y }
}

fn overlap(a: RECT, b: RECT) -> RECT {
    RECT {
        left: a.left.max(b.left),
        top: a.top.max(b.top),
        right: a.right.min(b.right),
        bottom: a.bottom.min(b.bottom),
    }
}

fn is_usable(r: &RECT) -> bool {
    size(r).0 >= 40 && size(r).1 >= 12
}

/// Long text scrolls inside the box, and programs report all of it. Keep the part that shows.
fn visible_text(text: RECT, parents: &[RECT]) -> RECT {
    parents.iter().take(4).fold(text, |seen, parent| {
        let part = overlap(seen, *parent);
        if is_usable(&part) { part } else { seen }
    })
}

/// The widest layout box that still lies between the border lines found on the screen.
/// Without lines, the largest one that only adds some padding.
fn frame(text: RECT, parents: &[RECT], top: Option<i32>, bottom: Option<i32>, scale: f32) -> RECT {
    let (w, h) = size(&text);
    let fits = |r: &&RECT| {
        let (pw, ph) = size(r);
        let contains = r.left <= text.left + 2 && r.right >= text.right - 2
            && r.top <= text.top + 2 && r.bottom >= text.bottom - 2;
        let upright = match (top, bottom) {
            (Some(top), Some(bottom)) => r.top >= top - 3 && r.bottom <= bottom + 3,
            _ => (ph - h) as f32 <= 36.0 * scale,
        };
        contains && upright && (pw - w) as f32 <= 160.0 * scale
    };
    let widest = parents.iter().filter(fits).max_by_key(|r| size(r)).copied().unwrap_or(text);
    let beside = if size(&widest).0 - w < (8.0 * scale) as i32 { (8.0 * scale) as i32 } else { 0 };
    match (top, bottom) {
        (Some(top), Some(bottom)) => {
            RECT { left: widest.left - beside, top, right: widest.right + beside, bottom }
        }
        _ => {
            let above = if size(&widest).1 - h < (8.0 * scale) as i32 { (8.0 * scale) as i32 } else { 0 };
            grow(widest, beside, above)
        }
    }
}

unsafe fn parents_of(automation: &IUIAutomation, element: &IUIAutomationElement) -> Vec<RECT> {
    let mut found = Vec::new();
    if let Ok(walker) = automation.RawViewWalker() {
        let mut inner = element.clone();
        for _ in 0..9 {
            let Ok(outer) = walker.GetParentElement(&inner) else { break };
            let Ok(rect) = outer.CurrentBoundingRectangle() else { break };
            found.push(rect);
            inner = outer;
        }
    }
    found
}

/// The input box with its frame, None while the program has not told us yet
unsafe fn ask(automation: &IUIAutomation, window: &RECT, scale: f32) -> Option<Place> {
    let element = automation.GetFocusedElement().ok()?;
    let kind = element.CurrentControlType().ok()?;
    let rect = overlap(element.CurrentBoundingRectangle().ok()?, *window);
    if !is_usable(&rect) {
        return None;
    }
    if kind == UIA_DocumentControlTypeId {
        // In a browser this is the whole page, in Word or Notepad the area to write in
        let is_page = element.CurrentFrameworkId().is_ok_and(|id| id.to_string() == "Chrome");
        let on_dark = || Picture::take(rect).is_some_and(|p| p.is_dark(&rect));
        return (!is_page)
            .then(|| Place { rect, scale, radius: 4.0 * scale, on_dark: on_dark(), looks: None });
    }
    if kind != UIA_EditControlTypeId {
        return None;
    }
    let parents = parents_of(automation, &element);
    let text = overlap(visible_text(rect, &parents), *window);
    let reach = (150.0 * scale) as i32;
    let picture = Picture::take(overlap(grow(text, reach, reach), *window));
    let (top, bottom) = picture.as_ref().map_or((None, None), |p| p.border(&text));
    let rect = overlap(frame(text, &parents, top, bottom, scale), *window);
    let (rect, radius) = picture.as_ref().map_or((rect, None), |p| p.outline(rect, scale));
    let radius = radius.unwrap_or(12.0 * scale);
    let looks = picture.as_ref().and_then(|p| {
        p.looks(rect, radius).filter(|looks| p.refit(rect, looks, None) == Fit::Same)
    });
    Some(Place { rect, scale, radius, on_dark: picture.is_some_and(|p| p.is_dark(&text)), looks })
}

unsafe fn from_automation(window: &RECT, scale: f32, patience: Duration) -> Option<Place> {
    let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
    let started = Instant::now();
    let found = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok().and_then(
        |automation: IUIAutomation| loop {
            let found = ask(&automation, window, scale);
            if found.is_some() || started.elapsed() >= patience {
                break found;
            }
            std::thread::sleep(Duration::from_millis(60));
        },
    );
    if initialized {
        CoUninitialize();
    }
    found
}

/// Any question makes a browser start to describe its page
pub fn wake() {
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let _ = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
            .and_then(|automation| automation.GetFocusedElement())
            .and_then(|element| element.CurrentControlType());
        if initialized {
            CoUninitialize();
        }
    }
}

/// Older programs say nothing about their input boxes, but each one is a window of its own
unsafe fn from_control(hwnd: HWND, window: &RECT, scale: f32) -> Option<Place> {
    let mut info =
        GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    GetGUIThreadInfo(GetWindowThreadProcessId(hwnd, None), &mut info).ok()?;
    if info.hwndFocus.0.is_null() || info.hwndFocus == hwnd {
        return None;
    }
    let mut rect = RECT::default();
    GetWindowRect(info.hwndFocus, &mut rect).ok()?;
    let rect = overlap(rect, *window);
    // As large as the window means it is the whole interface and not a box
    let ((w, h), (ww, wh)) = (size(&rect), size(window));
    if !is_usable(&rect) || w * 100 >= ww * 95 && h * 100 >= wh * 85 {
        return None;
    }
    let on_dark = Picture::take(rect).is_some_and(|p| p.is_dark(&rect));
    Some(Place { rect, scale, radius: 4.0 * scale, on_dark, looks: None })
}

pub fn find(hwnd: HWND) -> Option<Place> {
    find_within(hwnd, PATIENCE)
}

/// The box is somewhere else: ask once, without waiting
pub fn find_again(hwnd: HWND) -> Option<Place> {
    find_within(hwnd, Duration::ZERO)
}

fn find_within(hwnd: HWND, patience: Duration) -> Option<Place> {
    unsafe {
        let mut window = RECT::default();
        GetWindowRect(hwnd, &mut window).ok()?;
        let middle = POINT { x: (window.left + window.right) / 2, y: (window.top + window.bottom) / 2 };
        let mut monitor =
            MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        // A maximized window is a little larger than the screen
        if GetMonitorInfoW(MonitorFromPoint(middle, MONITOR_DEFAULTTONEAREST), &mut monitor).as_bool()
            && size(&window).0 >= size(&monitor.rcMonitor).0
        {
            window = overlap(window, monitor.rcMonitor);
        }
        let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
        from_automation(&window, scale, patience)
            .or_else(|| from_control(hwnd, &window, scale))
            .filter(|place| is_usable(&place.rect))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, y: i32, w: i32, h: i32) -> RECT {
        RECT { left: x, top: y, right: x + w, bottom: y + h }
    }

    /// Sizes measured in Claude at 150% scaling
    fn claude() -> (RECT, Vec<RECT>) {
        let parents = vec![
            at(495, 1259, 1099, 32), at(507, 1242, 1087, 66), at(519, 1254, 1075, 42),
            at(465, 1254, 1129, 42), at(453, 1242, 1153, 66), at(453, 1242, 1153, 114),
            at(405, 1242, 1249, 114), at(348, 66, 1364, 1290),
        ];
        (at(519, 1259, 1075, 32), parents)
    }

    #[test]
    fn claude_gets_its_rounded_frame() {
        let (text, parents) = claude();
        assert_eq!(frame(text, &parents, Some(1242), Some(1308), 1.5), at(453, 1242, 1153, 66));
        assert_eq!(frame(text, &parents, None, None, 1.5), at(453, 1242, 1153, 66), "no line seen");
    }

    #[test]
    fn claude_with_pictures_above_the_text() {
        let text = at(519, 1259, 1075, 32);
        let parents = [at(465, 1254, 1129, 42), at(453, 1122, 1153, 186), at(453, 1122, 1153, 234)];
        assert_eq!(frame(text, &parents, Some(1122), Some(1308), 1.5), at(453, 1122, 1153, 186));
    }

    #[test]
    fn wechat_includes_the_row_of_buttons() {
        let text = at(1762, 1122, 772, 118);
        let parents = [at(1744, 1110, 802, 130), at(1732, 1108, 826, 210), at(1732, 120, 826, 1198)];
        assert_eq!(frame(text, &parents, Some(1110), Some(1306), 1.5), at(1744, 1110, 802, 196));
    }

    #[test]
    fn a_plain_box_gets_some_room() {
        assert_eq!(frame(at(100, 100, 300, 30), &[], None, None, 1.0), at(92, 92, 316, 46));
    }

    #[test]
    fn long_text_is_cut_to_the_part_that_shows() {
        let scrolled = at(519, 300, 1075, 1000);
        let parents = [at(495, 300, 1099, 1000), at(507, 700, 1087, 600)];
        assert_eq!(visible_text(scrolled, &parents), at(519, 700, 1075, 600));
    }
}
