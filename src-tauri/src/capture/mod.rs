pub mod clipboard;
pub mod uia;

use crate::config::TriggerConfig;
use crate::diagnosis::is_same_program;
use std::sync::atomic::{AtomicBool, Ordering};

/// Our own windows ignore the trigger, except while the practice box has focus
static PRACTICE_ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn set_practice_active(active: bool) {
    PRACTICE_ACTIVE.store(active, Ordering::SeqCst);
}

#[derive(Debug, Clone)]
pub struct ForegroundInfo {
    pub hwnd: isize,
    pub process_name: String,
    pub is_self: bool,
    pub is_fullscreen: bool,
}

#[derive(Debug, Clone)]
pub struct CaptureResult {
    pub text: String,
    pub source_app: String,
    pub source_hwnd: isize,
    pub method: &'static str,
}

pub fn get_foreground_info() -> ForegroundInfo {
    #[cfg(windows)]
    unsafe {
        use windows::core::PWSTR;
        use windows::Win32::Foundation::{CloseHandle, RECT};
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        };
        use windows::Win32::System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsZoomed,
            GWL_STYLE, WS_THICKFRAME,
        };

        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return ForegroundInfo {
                hwnd: 0,
                process_name: String::new(),
                is_self: false,
                is_fullscreen: false,
            };
        }

        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let is_self = pid == std::process::id();

        let mut process_name = String::new();
        if let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            if QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok()
            {
                let full = String::from_utf16_lossy(&buf[..len as usize]);
                if let Some(name) = full.rsplit('\\').next() {
                    process_name = name.to_string();
                }
            }
            let _ = CloseHandle(handle);
        }

        let mut is_fullscreen = false;
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_ok() {
            let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(mon, &mut mi).as_bool() {
                let m = mi.rcMonitor;
                let covers = rect.left <= m.left
                    && rect.top <= m.top
                    && rect.right >= m.right
                    && rect.bottom >= m.bottom;
                // Exclude Windows desktop shell (explorer.exe) from fullscreen suppression
                let lower = process_name.to_lowercase();
                // With a hidden taskbar a maximized window covers the screen too, but it can still
                // be resized. Games and full-screen videos cannot.
                let resizable = GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0;
                let only_maximized = IsZoomed(hwnd).as_bool() && resizable;
                if covers && !only_maximized && lower != "explorer.exe" && !lower.is_empty() {
                    is_fullscreen = true;
                }
            }
        }

        ForegroundInfo {
            hwnd: hwnd.0 as isize,
            process_name,
            is_self,
            is_fullscreen,
        }
    }

    #[cfg(not(windows))]
    ForegroundInfo {
        hwnd: 0,
        process_name: String::new(),
        is_self: false,
        is_fullscreen: false,
    }
}

pub fn should_ignore_foreground(info: &ForegroundInfo, cfg: &TriggerConfig) -> bool {
    if info.is_self {
        return !PRACTICE_ACTIVE.load(Ordering::SeqCst);
    }
    if cfg.disable_in_fullscreen && info.is_fullscreen {
        return true;
    }
    if !info.process_name.is_empty() {
        return cfg.blacklist_processes.iter().any(|b| is_same_program(b, &info.process_name));
    }
    false
}

/// Pasting here types into a command line and may run it
pub fn is_terminal(process_name: &str) -> bool {
    const NAMES: [&str; 10] = [
        "windowsterminal.exe", "openconsole.exe", "conhost.exe", "cmd.exe", "powershell.exe",
        "pwsh.exe", "mintty.exe", "wezterm-gui.exe", "alacritty.exe", "tabby.exe",
    ];
    NAMES.contains(&process_name.to_lowercase().as_str())
}

/// Terminals, and editors with a built-in terminal, where Ctrl+C can interrupt a program
pub fn hosts_terminal(process_name: &str) -> bool {
    const EDITORS: [&str; 4] = ["code.exe", "cursor.exe", "windsurf.exe", "antigravity.exe"];
    is_terminal(process_name) || EDITORS.contains(&process_name.to_lowercase().as_str())
}

/// Two-stage selection capture:
/// Stage 1: Windows UI Automation (zero clipboard pollution, zero key injection, 2-8ms)
/// Stage 2: Safe clipboard fallback (neutralize held modifiers -> Ctrl+C -> seq poll -> restore)
pub fn capture_selected_text(cfg: &TriggerConfig) -> Option<CaptureResult> {
    let fg = get_foreground_info();
    if should_ignore_foreground(&fg, cfg) {
        return None;
    }

    // Small settle delay so target app commits mouse selection
    std::thread::sleep(std::time::Duration::from_millis(28));

    if cfg.capture_method != "clipboard_only" {
        if let Some(text) = uia::try_get_selected_text_uia() {
            let cleaned = text.trim().to_string();
            if !cleaned.is_empty() {
                return Some(CaptureResult {
                    text: cleaned,
                    source_app: fg.process_name,
                    source_hwnd: fg.hwnd,
                    method: "uia",
                });
            }
        }
    }

    let copied = clipboard::copy_selection(hosts_terminal(&fg.process_name), cfg.restore_clipboard);
    // The card may stay open for long, and a copied picture is large
    clipboard::forget_kept();
    if let Ok(Some(text)) = copied {
        let cleaned = text.trim().to_string();
        if !cleaned.is_empty() {
            return Some(CaptureResult {
                text: cleaned,
                source_app: fg.process_name,
                source_hwnd: fg.hwnd,
                method: "clipboard",
            });
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_window_only_reacts_while_practising() {
        let cfg = TriggerConfig::default();
        let info = ForegroundInfo {
            hwnd: 1,
            process_name: "crystal-translate.exe".into(),
            is_self: true,
            is_fullscreen: true,
        };
        assert!(should_ignore_foreground(&info, &cfg));
        set_practice_active(true);
        assert!(!should_ignore_foreground(&info, &cfg));
        set_practice_active(false);
        assert!(should_ignore_foreground(&info, &cfg));
    }
}
