//! Reading and replacing the selection through the clipboard, the one channel nearly every
//! application supports. Whatever the user had copied, images and files included, is put back.

#[cfg(windows)]
mod native {
    use crate::hook::SYNTHETIC_EXTRA_INFO;
    use parking_lot::Mutex;
    use std::time::{Duration, Instant};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::Memory::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};

    const CF_UNICODETEXT: u32 = 13;
    /// Electron apps can take a few hundred milliseconds to answer Ctrl+C
    const COPY_TIMEOUT: Duration = Duration::from_millis(700);
    /// Applications read the clipboard some time after Ctrl+V; restoring earlier pastes old content
    const PASTE_SETTLE: Duration = Duration::from_millis(450);
    const MAX_SNAPSHOT_BYTES: usize = 256 * 1024 * 1024;

    fn sleep_ms(ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    struct OpenedClipboard;

    impl OpenedClipboard {
        /// Other programs hold the clipboard briefly, so retry for up to 400 ms
        fn open() -> Result<Self, String> {
            for _ in 0..40 {
                if unsafe { OpenClipboard(None) }.is_ok() {
                    return Ok(Self);
                }
                sleep_ms(10);
            }
            Err("剪贴板正被其他软件占用，请再试一次".into())
        }
    }

    impl Drop for OpenedClipboard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseClipboard();
            }
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Snapshot(pub Vec<(u32, Vec<u8>)>);

    /// Formats that are not plain memory are skipped. Windows rebuilds bitmaps from the kept DIB.
    fn is_memory_format(format: u32) -> bool {
        if matches!(format, 2 | 3 | 9 | 14 | 0x80..=0x8F | 0x200..=0x3FF) {
            return false;
        }
        let mut name = [0u16; 64];
        let len = unsafe { GetClipboardFormatNameW(format, &mut name) }.max(0) as usize;
        let name = String::from_utf16_lossy(&name[..len]);
        name != "DataObject" && name != "Ole Private Data"
    }

    unsafe fn read_format(format: u32) -> Option<Vec<u8>> {
        let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
        let size = GlobalSize(memory);
        let ptr = GlobalLock(memory);
        if ptr.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(ptr as *const u8, size).to_vec();
        let _ = GlobalUnlock(memory);
        Some(bytes)
    }

    unsafe fn write_format(format: u32, bytes: &[u8]) -> Result<(), String> {
        let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)).map_err(|e| e.to_string())?;
        let ptr = GlobalLock(memory);
        if ptr.is_null() {
            return Err("剪贴板内存不足".into());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr as *mut u8, bytes.len());
        let _ = GlobalUnlock(memory);
        SetClipboardData(format, HANDLE(memory.0))
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub fn snapshot() -> Result<Snapshot, String> {
        let _open = OpenedClipboard::open()?;
        let mut items = Vec::new();
        let mut total = 0;
        let mut format = 0;
        loop {
            format = unsafe { EnumClipboardFormats(format) };
            if format == 0 {
                break;
            }
            if !is_memory_format(format) {
                continue;
            }
            if let Some(bytes) = unsafe { read_format(format) } {
                total += bytes.len();
                if total > MAX_SNAPSHOT_BYTES {
                    return Err("剪贴板内容过大，无法保证还原，已取消翻译".into());
                }
                items.push((format, bytes));
            }
        }
        Ok(Snapshot(items))
    }

    /// The content we put back after copying the selection, and the state of the clipboard then.
    /// If nothing changed until we paste, it need not be read a second time. Large tables and
    /// pictures make that slow.
    static KEPT: Mutex<Option<(u32, Snapshot)>> = Mutex::new(None);

    pub fn forget_kept() {
        *KEPT.lock() = None;
    }

    fn snapshot_or_kept() -> Result<Snapshot, String> {
        let now = unsafe { GetClipboardSequenceNumber() };
        match KEPT.lock().take() {
            Some((sequence, kept)) if sequence == now => Ok(kept),
            _ => snapshot(),
        }
    }

    pub fn restore(snapshot: &Snapshot) -> Result<(), String> {
        let _open = OpenedClipboard::open()?;
        unsafe {
            EmptyClipboard().map_err(|e| e.to_string())?;
            if snapshot.0.is_empty() {
                return Ok(());
            }
            hide_from_history();
            for (format, bytes) in &snapshot.0 {
                let _ = write_format(*format, bytes);
            }
        }
        Ok(())
    }

    /// Keep our temporary content out of Win+V history and cloud sync
    unsafe fn hide_from_history() {
        let names: [PCWSTR; 3] = [
            w!("ExcludeClipboardContentFromMonitorProcessing"),
            w!("CanIncludeInClipboardHistory"),
            w!("CanUploadToCloudClipboard"),
        ];
        for name in names {
            let format = RegisterClipboardFormatW(name);
            if format != 0 {
                let _ = write_format(format, &0u32.to_le_bytes());
            }
        }
    }

    /// Classic text boxes show a lone line feed as nothing, and AI models answer with those
    pub fn windows_lines(text: &str) -> String {
        text.replace("\r\n", "\n").replace('\n', "\r\n")
    }

    fn write_text(text: &str) -> Result<(), String> {
        let bytes: Vec<u8> = windows_lines(text)
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        let _open = OpenedClipboard::open()?;
        unsafe {
            EmptyClipboard().map_err(|e| e.to_string())?;
            hide_from_history();
            write_format(CF_UNICODETEXT, &bytes)
        }
    }

    fn read_text() -> Result<Option<String>, String> {
        let _open = OpenedClipboard::open()?;
        Ok(unsafe { read_format(CF_UNICODETEXT) }.map(|bytes| {
            let units: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .take_while(|&u| u != 0)
                .collect();
            String::from_utf16_lossy(&units)
        }))
    }

    fn key(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) } as u16,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: SYNTHETIC_EXTRA_INFO,
                },
            },
        }
    }

    fn send(inputs: &[INPUT]) -> Result<(), String> {
        let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent as usize == inputs.len() {
            Ok(())
        } else {
            Err("这个软件不允许模拟按键（可能以管理员身份运行）".into())
        }
    }

    fn press_ctrl(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> Result<(), String> {
        send(&[
            key(VK_LCONTROL, KEYBD_EVENT_FLAGS(0)),
            key(vk, flags),
            key(vk, KEYEVENTF_KEYUP | flags),
            key(VK_LCONTROL, KEYEVENTF_KEYUP),
        ])
    }

    /// Held modifiers would turn Ctrl+C into another shortcut. Wait for the user to let go,
    /// then release whatever is still down.
    fn settle_modifiers(wait: Duration) -> Result<(), String> {
        const KEYS: [VIRTUAL_KEY; 8] = [
            VK_LMENU, VK_RMENU, VK_LSHIFT, VK_RSHIFT, VK_LWIN, VK_RWIN, VK_LCONTROL, VK_RCONTROL,
        ];
        let held = || -> Vec<VIRTUAL_KEY> {
            KEYS.into_iter()
                .filter(|vk| unsafe { GetAsyncKeyState(vk.0 as i32) } as u16 & 0x8000 != 0)
                .collect()
        };
        let start = Instant::now();
        while !held().is_empty() {
            if start.elapsed() >= wait {
                // An unassigned key first, so releasing Alt does not open the menu bar
                let mut inputs = vec![
                    key(VIRTUAL_KEY(0xE8), KEYBD_EVENT_FLAGS(0)),
                    key(VIRTUAL_KEY(0xE8), KEYEVENTF_KEYUP),
                ];
                for vk in held() {
                    let extended = [VK_RMENU, VK_RCONTROL, VK_LWIN, VK_RWIN].contains(&vk);
                    let flags = if extended { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
                    inputs.push(key(vk, KEYEVENTF_KEYUP | flags));
                }
                send(&inputs)?;
                break;
            }
            sleep_ms(5);
        }
        sleep_ms(15);
        Ok(())
    }

    /// Copy the current selection. `Ok(None)` means nothing was copied, so nothing is selected.
    pub fn copy_selection(
        use_ctrl_insert: bool,
        keep_clipboard: bool,
    ) -> Result<Option<String>, String> {
        settle_modifiers(Duration::from_millis(1500))?;
        let before = if keep_clipboard { Some(snapshot()?) } else { None };
        let sequence = unsafe { GetClipboardSequenceNumber() };
        if use_ctrl_insert {
            press_ctrl(VK_INSERT, KEYEVENTF_EXTENDEDKEY)?;
        } else {
            press_ctrl(VK_C, KEYBD_EVENT_FLAGS(0))?;
        }

        let start = Instant::now();
        while unsafe { GetClipboardSequenceNumber() } == sequence {
            if start.elapsed() >= COPY_TIMEOUT {
                return Ok(None);
            }
            sleep_ms(8);
        }
        sleep_ms(10);
        let text = read_text();
        if let Some(before) = before {
            restore(&before)?;
            *KEPT.lock() = Some((unsafe { GetClipboardSequenceNumber() }, before));
        }
        text
    }

    /// Replace the selection in the focused application.
    pub fn paste_text(text: &str, keep_clipboard: bool) -> Result<(), String> {
        settle_modifiers(Duration::from_millis(300))?;
        let before = if keep_clipboard { Some(snapshot_or_kept()?) } else { None };
        if let Err(e) = write_text(text) {
            if let Some(before) = &before {
                let _ = restore(before);
            }
            return Err(e);
        }
        let sequence = unsafe { GetClipboardSequenceNumber() };
        let pasted = press_ctrl(VK_V, KEYBD_EVENT_FLAGS(0));
        if let Some(before) = before {
            std::thread::sleep(PASTE_SETTLE);
            // Leave it alone if something new was copied meanwhile
            if unsafe { GetClipboardSequenceNumber() } == sequence {
                // The text is replaced already, so this must not be reported as a failed translation
                if let Err(e) = restore(&before).or_else(|_| restore(&before)) {
                    eprintln!("[clipboard] not put back: {e}");
                }
            }
        }
        pasted
    }

    pub fn undo(target_hwnd: isize) -> Result<(), String> {
        if !focus_window(target_hwnd) {
            return Err("原来的窗口不在了，没有撤回".into());
        }
        settle_modifiers(Duration::ZERO)?;
        press_ctrl(VK_Z, KEYBD_EVENT_FLAGS(0))
    }

    /// Bring a window to the front. False if it did not get there, and then nothing may be typed:
    /// the keys would go to whatever is in front instead.
    pub fn focus_window(hwnd: isize) -> bool {
        let target = HWND(hwnd as *mut std::ffi::c_void);
        unsafe {
            if hwnd == 0 {
                return false;
            }
            if GetForegroundWindow() != target {
                let _ = SetForegroundWindow(target);
                let start = Instant::now();
                while GetForegroundWindow() != target {
                    if start.elapsed() > Duration::from_millis(400) {
                        return false;
                    }
                    sleep_ms(10);
                }
                sleep_ms(20); // the control inside gets the focus a little later
            }
        }
        true
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn line_breaks_are_the_ones_of_windows() {
            assert_eq!(windows_lines("a\nb\r\nc\n"), "a\r\nb\r\nc\r\n");
        }

        /// Uses the real clipboard and puts its content back:
        /// cargo test --lib clipboard -- --ignored
        #[test]
        #[ignore]
        fn keeps_images_and_files() {
            let original = snapshot().unwrap();
            let mut dib = vec![0u8; 40 + 4];
            dib[0] = 40; // BITMAPINFOHEADER size
            dib[4] = 1; // width
            dib[8] = 1; // height
            dib[12] = 1; // planes
            dib[14] = 32; // bits per pixel
            let mut files = vec![0u8; 20];
            files[0] = 20; // offset of the file list
            files[16] = 1; // UTF-16
            files.extend("C:\\a.txt\0\0".encode_utf16().flat_map(u16::to_le_bytes));
            let wanted = Snapshot(vec![(8, dib), (15, files)]);
            let result = (|| -> Result<(Snapshot, Option<String>), String> {
                restore(&wanted)?;
                let saved = snapshot()?;
                write_text("临时译文 temp")?;
                let text = read_text()?;
                restore(&saved)?;
                Ok((snapshot()?, text))
            })();
            restore(&original).unwrap();
            let (after, text) = result.unwrap();
            assert_eq!(text.as_deref(), Some("临时译文 temp"));
            for item in &wanted.0 {
                let kept = after.0.iter().find(|(f, _)| *f == item.0).expect("format lost");
                assert_eq!(kept.1[..item.1.len()], item.1[..]);
            }
        }
    }
}

#[cfg(windows)]
pub use native::{
    copy_selection, focus_window, forget_kept, paste_text, undo as undo_in_window, windows_lines,
};

#[cfg(not(windows))]
mod stub {
    pub fn windows_lines(text: &str) -> String {
        text.into()
    }
    pub fn copy_selection(_: bool, _: bool) -> Result<Option<String>, String> {
        Ok(None)
    }
    pub fn paste_text(_: &str, _: bool) -> Result<(), String> {
        Err("仅支持 Windows".into())
    }
    pub fn focus_window(_: isize) -> bool {
        false
    }
    pub fn forget_kept() {}
    pub fn undo_in_window(_: isize) -> Result<(), String> {
        Err("仅支持 Windows".into())
    }
}
#[cfg(not(windows))]
pub use stub::{copy_selection, focus_window, forget_kept, paste_text, undo_in_window, windows_lines};
