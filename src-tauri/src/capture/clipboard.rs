use crate::hook::SYNTHETIC_EXTRA_INFO;

/// Stage 2: Safe clipboard fallback with modifier neutralization,
/// Win32 GetClipboardSequenceNumber polling, and automatic clipboard restoration.
/// `use_ctrl_insert` copies with Ctrl+Insert, because Ctrl+C would interrupt programs in a terminal.
pub fn try_get_selected_text_clipboard(restore_clipboard: bool, use_ctrl_insert: bool) -> Option<String> {
    #[cfg(windows)]
    {
        use arboard::Clipboard;
        use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
        use windows::Win32::UI::Input::KeyboardAndMouse::*;

        let mut clipboard = Clipboard::new().ok()?;
        let previous_text = if restore_clipboard {
            clipboard.get_text().ok()
        } else {
            None
        };

        let seq_before = unsafe { GetClipboardSequenceNumber() };

        // Neutralize any held Alt / Shift / Win modifiers so Ctrl+C never becomes Ctrl+Shift+C (DevTools) or Ctrl+Alt+C
        let mut prep_inputs: Vec<INPUT> = Vec::new();
        let conflict_vks = [VK_LMENU, VK_RMENU, VK_LSHIFT, VK_RSHIFT, VK_LWIN, VK_RWIN];
        let mut neutralized: Vec<VIRTUAL_KEY> = Vec::new();

        unsafe {
            for vk in conflict_vks {
                if (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 {
                    neutralized.push(vk);
                    prep_inputs.push(make_key_input(vk, KEYEVENTF_KEYUP));
                }
            }

            // If Alt was held, inject dummy scancode 0x00E8 before releasing Alt to suppress menu bar focus
            if neutralized.contains(&VK_LMENU) || neutralized.contains(&VK_RMENU) {
                prep_inputs.insert(
                    0,
                    INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: VIRTUAL_KEY(0),
                                wScan: 0x00E8,
                                dwFlags: KEYEVENTF_SCANCODE,
                                time: 0,
                                dwExtraInfo: SYNTHETIC_EXTRA_INFO,
                            },
                        },
                    },
                );
                prep_inputs.insert(
                    1,
                    INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: VIRTUAL_KEY(0),
                                wScan: 0x00E8,
                                dwFlags: KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP,
                                time: 0,
                                dwExtraInfo: SYNTHETIC_EXTRA_INFO,
                            },
                        },
                    },
                );
            }

            if !prep_inputs.is_empty() {
                SendInput(&prep_inputs, std::mem::size_of::<INPUT>() as i32);
                std::thread::sleep(std::time::Duration::from_millis(12));
            }

            // Send clean Ctrl+C (or Ctrl+Insert)
            let (copy_key, copy_flags) = if use_ctrl_insert {
                (VK_INSERT, KEYEVENTF_EXTENDEDKEY)
            } else {
                (VK_C, KEYBD_EVENT_FLAGS(0))
            };
            let copy_inputs = [
                make_key_input(VK_CONTROL, KEYBD_EVENT_FLAGS(0)),
                make_key_input(copy_key, copy_flags),
                make_key_input(copy_key, copy_flags | KEYEVENTF_KEYUP),
                make_key_input(VK_CONTROL, KEYEVENTF_KEYUP),
            ];
            SendInput(&copy_inputs, std::mem::size_of::<INPUT>() as i32);
        }

        // Poll clipboard sequence number up to 180ms (exits immediately once updated!)
        let mut changed = false;
        for _ in 0..22 {
            std::thread::sleep(std::time::Duration::from_millis(8));
            let seq_now = unsafe { GetClipboardSequenceNumber() };
            if seq_now != seq_before {
                changed = true;
                break;
            }
        }

        let captured = if changed {
            clipboard.get_text().ok()
        } else {
            None
        };

        if restore_clipboard && changed {
            if let Some(prev) = previous_text {
                let _ = clipboard.set_text(prev);
            }
        }

        captured
    }

    #[cfg(not(windows))]
    {
        let _ = restore_clipboard;
        None
    }
}

#[cfg(windows)]
fn make_key_input(
    vk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY,
    flags: windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS,
) -> windows::Win32::UI::Input::KeyboardAndMouse::INPUT {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: SYNTHETIC_EXTRA_INFO,
            },
        },
    }
}

/// Focus target window (if valid), write text into clipboard, and paste in-place (Ctrl+V).
/// Optionally restores the user's previous clipboard text after paste settles.
pub fn paste_text_into_window(
    text: &str,
    target_hwnd: isize,
    restore_clipboard: bool,
) -> Result<(), String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    let previous = if restore_clipboard {
        clipboard.get_text().ok()
    } else {
        None
    };

    clipboard
        .set_text(text.to_string())
        .map_err(|e| e.to_string())?;

    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};

        if target_hwnd != 0 {
            let target = HWND(target_hwnd as *mut std::ffi::c_void);
            if GetForegroundWindow() != target {
                let _ = SetForegroundWindow(target);
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
        } else {
            std::thread::sleep(std::time::Duration::from_millis(25));
        }

        // Neutralize any stray Alt/Shift modifiers before Ctrl+V
        let mut prep = Vec::new();
        for vk in [VK_LMENU, VK_RMENU, VK_LSHIFT, VK_RSHIFT] {
            if (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 {
                prep.push(make_key_input(vk, KEYEVENTF_KEYUP));
            }
        }
        if !prep.is_empty() {
            SendInput(&prep, std::mem::size_of::<INPUT>() as i32);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        let paste_inputs = [
            make_key_input(VK_CONTROL, KEYBD_EVENT_FLAGS(0)),
            make_key_input(VK_V, KEYBD_EVENT_FLAGS(0)),
            make_key_input(VK_V, KEYEVENTF_KEYUP),
            make_key_input(VK_CONTROL, KEYEVENTF_KEYUP),
        ];
        SendInput(&paste_inputs, std::mem::size_of::<INPUT>() as i32);
    }

    if restore_clipboard {
        if let Some(prev) = previous {
            std::thread::sleep(std::time::Duration::from_millis(90));
            let _ = clipboard.set_text(prev);
        }
    }

    Ok(())
}

/// Undo the most recent in-place replacement in the target window via native Ctrl+Z,
/// and also place the original sentence into clipboard as an extra recovery fallback.
pub fn undo_paste_in_window(target_hwnd: isize, original_text: &str) -> Result<(), String> {
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let _ = cb.set_text(original_text.to_string());
    }

    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};

        if target_hwnd != 0 {
            let target = HWND(target_hwnd as *mut std::ffi::c_void);
            if GetForegroundWindow() != target {
                let _ = SetForegroundWindow(target);
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
        }

        // A custom undo shortcut may still be held: Alt or Shift would change Ctrl+Z
        let mut prep = Vec::new();
        for vk in [VK_LMENU, VK_RMENU, VK_LSHIFT, VK_RSHIFT] {
            if (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 {
                prep.push(make_key_input(vk, KEYEVENTF_KEYUP));
            }
        }
        if !prep.is_empty() {
            // Unassigned key first, so releasing Alt does not open the menu bar
            prep.insert(0, make_key_input(VIRTUAL_KEY(0xE8), KEYBD_EVENT_FLAGS(0)));
            prep.insert(1, make_key_input(VIRTUAL_KEY(0xE8), KEYEVENTF_KEYUP));
            SendInput(&prep, std::mem::size_of::<INPUT>() as i32);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        let undo_inputs = [
            make_key_input(VK_CONTROL, KEYBD_EVENT_FLAGS(0)),
            make_key_input(VK_Z, KEYBD_EVENT_FLAGS(0)),
            make_key_input(VK_Z, KEYEVENTF_KEYUP),
            make_key_input(VK_CONTROL, KEYEVENTF_KEYUP),
        ];
        SendInput(&undo_inputs, std::mem::size_of::<INPUT>() as i32);
    }

    Ok(())
}
