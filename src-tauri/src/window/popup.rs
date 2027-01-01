use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Manager, WebviewWindow};

static POPUP_PINNED: AtomicBool = AtomicBool::new(false);
static POPUP_VISIBLE: AtomicBool = AtomicBool::new(false);
static POPUP_SHOWN_AT_MS: AtomicU64 = AtomicU64::new(0);

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn is_popup_pinned() -> bool {
    POPUP_PINNED.load(Ordering::SeqCst)
}

pub fn set_popup_pinned(pinned: bool) {
    POPUP_PINNED.store(pinned, Ordering::SeqCst);
}

pub fn is_popup_visible() -> bool {
    POPUP_VISIBLE.load(Ordering::SeqCst)
}

pub fn popup_outside_click_ready() -> bool {
    let shown_at = POPUP_SHOWN_AT_MS.load(Ordering::SeqCst);
    now_epoch_ms().saturating_sub(shown_at) >= 180
}

pub fn apply_win11_window_polish(window: &WebviewWindow, dark_mode: bool, is_popup: bool) {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
            DWMWCP_ROUND,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GetWindowLongW, SetWindowLongW, GWL_EXSTYLE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        };

        if let Ok(raw) = window.hwnd() {
            let hwnd = HWND(raw.0 as _);

            // Native crisp Windows 11 rounded corners
            let corner_pref = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner_pref as *const _ as *const _,
                std::mem::size_of_val(&corner_pref) as u32,
            );

            // Sync native shadow & frame dark/light tone
            let dark_val: i32 = if dark_mode { 1 } else { 0 };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark_val as *const _ as *const _,
                std::mem::size_of_val(&dark_val) as u32,
            );

            if is_popup {
                // Keep WS_EX_TOOLWINDOW (hide from taskbar/Alt-Tab), intentionally do NOT lock
                // WS_EX_NOACTIVATE permanently because permanent WS_EX_NOACTIVATE causes WebView2
                // to drop first-click DOM button events on Windows 11. Non-focus-stealing display
                // is achieved cleanly via SW_SHOWNOACTIVATE + SWP_NOACTIVATE on show.
                let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
                let next = (ex | (WS_EX_TOOLWINDOW.0 as i32)) & !(WS_EX_NOACTIVATE.0 as i32);
                SetWindowLongW(hwnd, GWL_EXSTYLE, next);
            }
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (window, dark_mode, is_popup);
    }
}

/// Position and show the floating translation popup near cursor_x/cursor_y
/// WITHOUT stealing focus from the user's active application (SW_SHOWNOACTIVATE + SWP_NOACTIVATE).
/// Accounts for multi-monitor physical coordinates, DPI scale factor, and Windows taskbar rcWork.
pub fn show_popup_near_cursor(
    window: &WebviewWindow,
    cursor_x: i32,
    cursor_y: i32,
    logical_width: u32,
    logical_height: u32,
) {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::{HWND, POINT};
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        };
        use windows::Win32::UI::HiDpi::GetDpiForWindow;
        use windows::Win32::UI::WindowsAndMessaging::{
            SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW,
            SW_SHOWNOACTIVATE,
        };

        if let Ok(raw) = window.hwnd() {
            let hwnd = HWND(raw.0 as _);
            let dpi = GetDpiForWindow(hwnd).max(96) as f64;
            let scale = dpi / 96.0;
            let phys_w = (logical_width as f64 * scale).round() as i32;
            let phys_h = (logical_height as f64 * scale).round() as i32;
            let margin = (14.0 * scale).round() as i32;

            let mon =
                MonitorFromPoint(POINT { x: cursor_x, y: cursor_y }, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };

            let (work_left, work_top, work_right, work_bottom) =
                if GetMonitorInfoW(mon, &mut mi).as_bool() {
                    let r = mi.rcWork;
                    (r.left, r.top, r.right, r.bottom)
                } else {
                    (0, 0, 1920, 1040)
                };

            let mut x = cursor_x + margin;
            let mut y = cursor_y + margin;

            if x + phys_w > work_right - 8 {
                x = (cursor_x - phys_w - margin).max(work_left + 8);
            }
            if y + phys_h > work_bottom - 8 {
                y = (cursor_y - phys_h - margin).max(work_top + 8);
            }
            x = x.clamp(work_left + 8, (work_right - phys_w - 8).max(work_left + 8));
            y = y.clamp(work_top + 8, (work_bottom - phys_h - 8).max(work_top + 8));

            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                x,
                y,
                phys_w,
                phys_h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            POPUP_SHOWN_AT_MS.store(now_epoch_ms(), Ordering::SeqCst);
            POPUP_VISIBLE.store(true, Ordering::SeqCst);
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (window, cursor_x, cursor_y, logical_width, logical_height);
        let _ = window.show();
        POPUP_SHOWN_AT_MS.store(now_epoch_ms(), Ordering::SeqCst);
        POPUP_VISIBLE.store(true, Ordering::SeqCst);
    }
}

pub fn resize_popup_preserve_anchor(
    window: &WebviewWindow,
    logical_width: u32,
    logical_height: u32,
) {
    if !is_popup_visible() {
        return;
    }

    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::{HWND, POINT, RECT};
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        };
        use windows::Win32::UI::HiDpi::GetDpiForWindow;
        use windows::Win32::UI::WindowsAndMessaging::{
            GetWindowRect, SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE,
        };

        if let Ok(raw) = window.hwnd() {
            let hwnd = HWND(raw.0 as _);
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect).is_ok() {
                let dpi = GetDpiForWindow(hwnd).max(96) as f64;
                let scale = dpi / 96.0;
                let phys_w = (logical_width as f64 * scale).round() as i32;
                let phys_h = (logical_height as f64 * scale).round() as i32;

                let mon = MonitorFromPoint(
                    POINT {
                        x: rect.left,
                        y: rect.top,
                    },
                    MONITOR_DEFAULTTONEAREST,
                );
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                let (mut x, mut y) = (rect.left, rect.top);
                if GetMonitorInfoW(mon, &mut mi).as_bool() {
                    let r = mi.rcWork;
                    if x + phys_w > r.right - 8 {
                        x = (r.right - phys_w - 8).max(r.left + 8);
                    }
                    if y + phys_h > r.bottom - 8 {
                        y = (r.bottom - phys_h - 8).max(r.top + 8);
                    }
                }

                let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, phys_w, phys_h, SWP_NOACTIVATE);
            }
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (window, logical_width, logical_height);
    }
}

/// Reliably hide the popup immediately via BOTH direct Win32 SW_HIDE / SWP_HIDEWINDOW
/// and Tauri's window.hide(), avoiding Tao cached-visibility desyncs.
pub fn hide_popup(window: &WebviewWindow) {
    POPUP_VISIBLE.store(false, Ordering::SeqCst);
    POPUP_PINNED.store(false, Ordering::SeqCst);

    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{
            SetWindowPos, ShowWindow, HWND_NOTOPMOST, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE,
            SWP_NOSIZE, SW_HIDE,
        };

        if let Ok(raw) = window.hwnd() {
            let hwnd = HWND(raw.0 as _);
            let _ = ShowWindow(hwnd, SW_HIDE);
            let _ = SetWindowPos(
                hwnd,
                HWND_NOTOPMOST,
                0,
                0,
                0,
                0,
                SWP_HIDEWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
            );
        }
    }

    let _ = window.hide();
    crate::window::manager::release_popup_later(window.app_handle());
}

pub fn is_point_inside_popup(window: &WebviewWindow, x: i32, y: i32) -> bool {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::{HWND, RECT};
        use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

        if let Ok(raw) = window.hwnd() {
            let hwnd = HWND(raw.0 as _);
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect).is_ok() {
                return x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom;
            }
        }
        false
    }

    #[cfg(not(windows))]
    {
        let _ = (window, x, y);
        false
    }
}
