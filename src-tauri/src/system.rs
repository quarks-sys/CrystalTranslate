//! What is running on this computer. Used by the self-check and by the list of ignored programs.

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RunningApp {
    pub process_name: String,
    pub title: String,
    /// Runs with administrator rights, so Windows hides its keys from us
    pub elevated: bool,
}

/// Programs with a visible window, one entry each, sorted by name
#[cfg(windows)]
pub fn running_apps() -> Vec<RunningApp> {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowLongW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
        GWL_EXSTYLE, WS_EX_TOOLWINDOW,
    };

    unsafe extern "system" fn collect(hwnd: HWND, found: LPARAM) -> BOOL {
        let found = &mut *(found.0 as *mut Vec<RunningApp>);
        let mut title = [0u16; 200];
        let len = GetWindowTextW(hwnd, &mut title).max(0) as usize;
        let tool = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0;
        // Store apps keep invisible windows that claim to be visible
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
        if len == 0 || tool || cloaked != 0 || !IsWindowVisible(hwnd).as_bool() {
            return true.into();
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != std::process::id() {
            if let Some((process_name, elevated)) = describe(pid) {
                if !found.iter().any(|a| a.process_name.eq_ignore_ascii_case(&process_name)) {
                    let title = String::from_utf16_lossy(&title[..len]);
                    found.push(RunningApp { process_name, title, elevated });
                }
            }
        }
        true.into()
    }

    let mut found: Vec<RunningApp> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut found as *mut _ as isize));
    }
    found.sort_by_key(|a| a.process_name.to_lowercase());
    found
}

#[cfg(windows)]
unsafe fn describe(pid: u32) -> Option<(String, bool)> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut path = [0u16; 512];
    let mut len = path.len() as u32;
    let named =
        QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut len);

    let mut token = HANDLE::default();
    let elevated = if OpenProcessToken(process, TOKEN_QUERY, &mut token).is_ok() {
        let mut info = TOKEN_ELEVATION::default();
        let mut size = 0;
        let asked = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut info as *mut _ as *mut _),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        );
        let _ = CloseHandle(token);
        asked.is_ok() && info.TokenIsElevated != 0
    } else {
        true // we may not even look
    };
    let _ = CloseHandle(process);
    named.ok()?;
    let path = String::from_utf16_lossy(&path[..len as usize]);
    Some((path.rsplit('\\').next()?.to_string(), elevated))
}

/// Whether we have administrator rights ourselves. Then nothing is hidden from us.
#[cfg(windows)]
pub fn is_elevated() -> bool {
    unsafe { describe(std::process::id()) }.is_some_and(|(_, elevated)| elevated)
}

#[cfg(not(windows))]
pub fn running_apps() -> Vec<RunningApp> {
    Vec::new()
}

#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    false
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn lists_each_program_once() {
        let apps = running_apps();
        for (i, app) in apps.iter().enumerate() {
            assert!(!app.process_name.contains('\\') && !app.title.is_empty());
            let again = |b: &RunningApp| b.process_name.eq_ignore_ascii_case(&app.process_name);
            assert!(!apps[i + 1..].iter().any(again));
        }
        assert!(unsafe { describe(std::process::id()) }.is_some());
    }
}
