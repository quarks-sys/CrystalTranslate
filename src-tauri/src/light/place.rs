//! Where to draw the light: around the input box, else the selected text, else the caret or mouse.

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Ole::SafeArrayDestroy;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern, UIA_TextPatternId,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetGUIThreadInfo, GetWindowRect, GetWindowThreadProcessId, GUITHREADINFO,
};

pub struct Place {
    pub rect: RECT,
    pub scale: f32,
}

pub fn size(r: &RECT) -> (i32, i32) {
    (r.right - r.left, r.bottom - r.top)
}

fn grow(r: RECT, by: i32) -> RECT {
    RECT { left: r.left - by, top: r.top - by, right: r.right + by, bottom: r.bottom + by }
}

fn overlap(a: RECT, b: RECT) -> RECT {
    RECT {
        left: a.left.max(b.left),
        top: a.top.max(b.top),
        right: a.right.min(b.right),
        bottom: a.bottom.min(b.bottom),
    }
}

/// A whole document is no input box: the light would run around the entire window
pub fn is_input_box(element: &RECT, window: &RECT) -> bool {
    let ((w, h), (ww, wh)) = (size(element), size(window));
    w >= 40 && h >= 12 && (h * 100 <= wh * 45 || w * 100 <= ww * 45 && h * 100 <= wh * 70)
}

/// Whether `outer` is still the same input box: the visible frame with its padding and small
/// buttons, and not the toolbar or panel around it
fn is_frame_of(text: &RECT, outer: &RECT, scale: f32) -> bool {
    let ((w, h), (ow, oh)) = (size(text), size(outer));
    let contains = outer.left <= text.left + 2
        && outer.top <= text.top + 2
        && outer.right >= text.right - 2
        && outer.bottom >= text.bottom - 2;
    contains && (oh - h) as f32 <= 36.0 * scale && (ow - w) as f32 <= 160.0 * scale
}

/// Most programs report only the text area as the input box, so look for the frame people see
unsafe fn visible_frame(
    automation: &IUIAutomation,
    element: &IUIAutomationElement,
    text: RECT,
    window: &RECT,
    scale: f32,
) -> RECT {
    let mut frame = text;
    if let Ok(walker) = automation.RawViewWalker() {
        let mut inner = element.clone();
        for _ in 0..8 {
            let Ok(outer) = walker.GetParentElement(&inner) else { break };
            let Ok(rect) = outer.CurrentBoundingRectangle() else { break };
            let rect = overlap(rect, *window);
            if !is_frame_of(&text, &rect, scale) {
                break;
            }
            if size(&rect).0 >= size(&frame).0 && size(&rect).1 >= size(&frame).1 {
                frame = rect;
            }
            inner = outer;
        }
    }
    // Without a frame, keep the line away from the letters
    let padding = text.top - frame.top + frame.bottom - text.bottom;
    if (padding as f32) < 8.0 * scale { grow(frame, (8.0 * scale) as i32) } else { frame }
}

unsafe fn selection_rect(automation: &IUIAutomation, element: &IUIAutomationElement) -> Option<RECT> {
    use windows::core::Interface;
    let pattern: IUIAutomationTextPattern =
        element.GetCurrentPattern(UIA_TextPatternId).ok()?.cast().ok()?;
    let ranges = pattern.GetSelection().ok()?;
    let mut found: Option<RECT> = None;
    for i in 0..ranges.Length().ok()?.min(8) {
        let array = ranges.GetElement(i).ok()?.GetBoundingRectangles().ok()?;
        let mut lines = std::ptr::null_mut();
        if let Ok(count) = automation.SafeArrayToRectNativeArray(array, &mut lines) {
            if !lines.is_null() {
                for line in std::slice::from_raw_parts(lines, count.max(0) as usize) {
                    let all = found.get_or_insert(*line);
                    all.left = all.left.min(line.left);
                    all.top = all.top.min(line.top);
                    all.right = all.right.max(line.right);
                    all.bottom = all.bottom.max(line.bottom);
                }
                CoTaskMemFree(Some(lines as _));
            }
        }
        let _ = SafeArrayDestroy(array);
    }
    found.filter(|r| size(r).0 >= 4 && size(r).1 >= 4)
}

unsafe fn ask(automation: &IUIAutomation, window: &RECT, scale: f32) -> Option<RECT> {
    let element = automation.GetFocusedElement().ok()?;
    let visible = overlap(element.CurrentBoundingRectangle().ok()?, *window);
    if is_input_box(&visible, window) {
        return Some(visible_frame(automation, &element, visible, window, scale));
    }
    let text = selection_rect(automation, &element)?;
    Some(grow(overlap(text, *window), (7.0 * scale) as i32))
}

unsafe fn from_automation(window: &RECT, scale: f32) -> Option<RECT> {
    let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
    let found = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok().and_then(
        |automation: IUIAutomation| {
            // Browsers and programs built on them only get ready when they are asked for the first time
            ask(&automation, window, scale).or_else(|| {
                (0..2).find_map(|_| {
                    std::thread::sleep(std::time::Duration::from_millis(80));
                    ask(&automation, window, scale)
                })
            })
        },
    );
    if initialized {
        CoUninitialize();
    }
    found
}

/// Programs without accessibility support often still have a normal Windows caret
unsafe fn from_caret(hwnd: HWND, scale: f32) -> Option<RECT> {
    let mut info = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    GetGUIThreadInfo(GetWindowThreadProcessId(hwnd, None), &mut info).ok()?;
    let caret = info.rcCaret;
    if info.hwndCaret.0.is_null() || size(&caret).1 < 6 {
        return None;
    }
    let mut at = POINT { x: caret.left, y: caret.top };
    ClientToScreen(info.hwndCaret, &mut at).ok().ok()?;
    Some(around(POINT { x: at.x, y: at.y + size(&caret).1 / 2 }, scale))
}

fn around(at: POINT, scale: f32) -> RECT {
    let (w, h) = ((90.0 * scale) as i32, (22.0 * scale) as i32);
    RECT { left: at.x - w, top: at.y - h, right: at.x + w, bottom: at.y + h }
}

pub fn find(hwnd: HWND) -> Option<Place> {
    unsafe {
        let mut window = RECT::default();
        GetWindowRect(hwnd, &mut window).ok()?;
        let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
        let rect = from_automation(&window, scale)
            .filter(|r| size(r).0 > 8 && size(r).1 > 8)
            .or_else(|| from_caret(hwnd, scale))
            .or_else(|| {
                let mut mouse = POINT::default();
                GetCursorPos(&mut mouse).ok()?;
                Some(around(mouse, scale))
            })?;
        // Nothing outside the program: a maximized window is a little larger than the screen
        let rect = overlap(rect, window);

        let middle = POINT { x: (rect.left + rect.right) / 2, y: (rect.top + rect.bottom) / 2 };
        let mut monitor =
            MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(MonitorFromPoint(middle, MONITOR_DEFAULTTONEAREST), &mut monitor).as_bool() {
            let rect = overlap(rect, monitor.rcMonitor);
            return (size(&rect).0 > 8 && size(&rect).1 > 8).then_some(Place { rect, scale });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_input_boxes_from_documents() {
        let window = RECT { left: 0, top: 0, right: 2560, bottom: 1368 };
        let at = |w, h| RECT { left: 100, top: 100, right: 100 + w, bottom: 100 + h };
        assert!(is_input_box(&at(1075, 32), &window), "Claude");
        assert!(is_input_box(&at(1000, 500), &window), "long message");
        assert!(!is_input_box(&at(2400, 1200), &window), "Word, Notepad, web page");
        assert!(!is_input_box(&at(0, 0), &window), "unknown");
        let chat = RECT { left: 1282, top: 0, right: 2564, bottom: 1324 };
        assert!(is_input_box(&RECT { left: 1762, top: 1122, right: 2534, bottom: 1240 }, &chat), "WeChat");
    }

    #[test]
    fn finds_the_frame_people_see() {
        let at = |x, y, w, h| RECT { left: x, top: y, right: x + w, bottom: y + h };
        let claude = at(704, 1259, 1075, 32);
        assert!(is_frame_of(&claude, &at(680, 1259, 1099, 32), 1.5));
        assert!(is_frame_of(&claude, &at(638, 1242, 1153, 66), 1.5), "rounded frame");
        assert!(!is_frame_of(&claude, &at(638, 1242, 1153, 114), 1.5), "frame with the row below");
        let wechat = at(1762, 1122, 772, 118);
        assert!(is_frame_of(&wechat, &at(1744, 1110, 802, 130), 1.5));
        assert!(!is_frame_of(&wechat, &at(1732, 1108, 826, 210), 1.5), "with the toolbar");
        assert!(!is_frame_of(&claude, &at(0, 0, 50, 50), 1.5), "elsewhere");
    }
}
