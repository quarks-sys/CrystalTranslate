use crate::config::TriggerConfig;
use parking_lot::RwLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::OnceLock;
use tokio::sync::mpsc::UnboundedSender;

#[derive(Debug, Clone)]
pub enum HookEvent {
    SelectionTriggered {
        cursor_x: i32,
        cursor_y: i32,
        target_override: Option<String>,
        held_key: String,
    },
    OutsideClick {
        x: i32,
        y: i32,
    },
    EscapePressed,
    RightClickUndo,
}

#[derive(Debug, Clone)]
pub struct HookSettings {
    pub enabled: bool,
    pub hold_key: String,
    pub secondary_hold_key: String,
    pub secondary_target: String,
    pub enable_drag_select: bool,
    pub enable_double_click_select: bool,
    pub drag_min_distance_px: i32,
    pub suppress_alt_menu: bool,
}

impl From<&TriggerConfig> for HookSettings {
    fn from(cfg: &TriggerConfig) -> Self {
        Self {
            enabled: cfg.enabled,
            hold_key: cfg.hold_key.clone(),
            secondary_hold_key: cfg.secondary_hold_key.clone(),
            secondary_target: cfg.secondary_target.clone(),
            enable_drag_select: cfg.enable_drag_select,
            enable_double_click_select: cfg.enable_double_click_select,
            drag_min_distance_px: cfg.drag_min_distance_px.max(2),
            suppress_alt_menu: cfg.suppress_alt_menu,
        }
    }
}

pub const SYNTHETIC_EXTRA_INFO: usize = 0x4352_5953; // "CRYS"

static SETTINGS: OnceLock<RwLock<HookSettings>> = OnceLock::new();
static SENDER: OnceLock<UnboundedSender<HookEvent>> = OnceLock::new();

// Lock-free atomic state for ultra-fast (< 0.05ms) low-level hook callbacks
static PRIMARY_HELD: AtomicBool = AtomicBool::new(false);
static SECONDARY_HELD: AtomicBool = AtomicBool::new(false);
static DRAGGING: AtomicBool = AtomicBool::new(false);
static DRAG_WAS_SECONDARY: AtomicBool = AtomicBool::new(false);
static DRAG_START_X: AtomicI32 = AtomicI32::new(0);
static DRAG_START_Y: AtomicI32 = AtomicI32::new(0);
static LAST_CLICK_MS: AtomicU64 = AtomicU64::new(0);
static LAST_CLICK_X: AtomicI32 = AtomicI32::new(0);
static LAST_CLICK_Y: AtomicI32 = AtomicI32::new(0);
static TRIGGERED_DURING_ALT: AtomicBool = AtomicBool::new(false);
static TRIGGERED_DURING_CAPS: AtomicBool = AtomicBool::new(false);
static UNDO_ARMED: AtomicBool = AtomicBool::new(false);
static UNDO_ARMED_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
static SWALLOW_NEXT_RBUTTONUP: AtomicBool = AtomicBool::new(false);

fn current_epoch_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn arm_right_click_undo(window_secs: u64) {
    let until = current_epoch_ms().saturating_add(window_secs.clamp(3, 60) * 1000);
    UNDO_ARMED_UNTIL_MS.store(until, Ordering::SeqCst);
    UNDO_ARMED.store(true, Ordering::SeqCst);
}

pub fn disarm_right_click_undo() {
    UNDO_ARMED.store(false, Ordering::SeqCst);
    UNDO_ARMED_UNTIL_MS.store(0, Ordering::SeqCst);
}

pub fn is_right_click_undo_armed() -> bool {
    if !UNDO_ARMED.load(Ordering::SeqCst) {
        return false;
    }
    let until = UNDO_ARMED_UNTIL_MS.load(Ordering::SeqCst);
    if current_epoch_ms() > until {
        UNDO_ARMED.store(false, Ordering::SeqCst);
        return false;
    }
    true
}

pub fn update_hook_settings(cfg: &TriggerConfig) {
    let settings = SETTINGS.get_or_init(|| RwLock::new(HookSettings::from(cfg)));
    *settings.write() = HookSettings::from(cfg);
    if !cfg.enabled {
        PRIMARY_HELD.store(false, Ordering::SeqCst);
        SECONDARY_HELD.store(false, Ordering::SeqCst);
        DRAGGING.store(false, Ordering::SeqCst);
    }
}

pub fn set_hook_enabled(enabled: bool) {
    if let Some(settings) = SETTINGS.get() {
        settings.write().enabled = enabled;
    }
    if !enabled {
        PRIMARY_HELD.store(false, Ordering::SeqCst);
        SECONDARY_HELD.store(false, Ordering::SeqCst);
        DRAGGING.store(false, Ordering::SeqCst);
    }
}

pub fn start_global_hooks(initial: &TriggerConfig, tx: UnboundedSender<HookEvent>) {
    let _ = SETTINGS.set(RwLock::new(HookSettings::from(initial)));
    let _ = SENDER.set(tx);

    #[cfg(windows)]
    std::thread::Builder::new()
        .name("crystal-win32-hooks".into())
        .spawn(|| unsafe {
            run_windows_hook_loop();
        })
        .expect("Failed to spawn Win32 hook thread");
}

#[cfg(windows)]
fn vk_matches_key(vk: u32, key_name: &str) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    match key_name {
        "alt" => vk == VK_LMENU.0 as u32 || vk == VK_RMENU.0 as u32 || vk == VK_MENU.0 as u32,
        "right_alt" => vk == VK_RMENU.0 as u32,
        "ctrl" => vk == VK_LCONTROL.0 as u32 || vk == VK_RCONTROL.0 as u32 || vk == VK_CONTROL.0 as u32,
        "right_ctrl" => vk == VK_RCONTROL.0 as u32,
        "shift" => vk == VK_LSHIFT.0 as u32 || vk == VK_RSHIFT.0 as u32 || vk == VK_SHIFT.0 as u32,
        "caps_lock" => vk == VK_CAPITAL.0 as u32,
        "backquote" => vk == VK_OEM_3.0 as u32,
        "f2" => vk == VK_F2.0 as u32,
        _ => false,
    }
}

#[cfg(windows)]
fn inject_alt_menu_suppressor() {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    const DUMMY_SCANCODE: u16 = 0x00E8;
    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: DUMMY_SCANCODE,
                    dwFlags: KEYEVENTF_SCANCODE,
                    time: 0,
                    dwExtraInfo: SYNTHETIC_EXTRA_INFO,
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: DUMMY_SCANCODE,
                    dwFlags: KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: SYNTHETIC_EXTRA_INFO,
                },
            },
        },
    ];
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(windows)]
fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(windows)]
unsafe extern "system" fn keyboard_hook_proc(
    n_code: i32,
    w_param: windows::Win32::Foundation::WPARAM,
    l_param: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::*;

    if n_code >= 0 {
        let kb = *(l_param.0 as *const KBDLLHOOKSTRUCT);
        // Ignore our own injected events (0x10 = LLKHF_INJECTED)
        if kb.dwExtraInfo == SYNTHETIC_EXTRA_INFO || (kb.flags.0 & 0x10) != 0 {
            return CallNextHookEx(None, n_code, w_param, l_param);
        }

        let msg = w_param.0 as u32;
        let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

        // Always allow Esc to dismiss the floating popup globally even when unfocused
        if is_down && kb.vkCode == 0x1B && crate::window::popup::is_popup_visible() {
            if let Some(tx) = SENDER.get() {
                let _ = tx.send(HookEvent::EscapePressed);
            }
        }

        if let Some(lock) = SETTINGS.get() {
            let cfg = lock.read();
            if cfg.enabled {
                if is_down || is_up {
                    // Disarm right-click undo if user resumes normal typing (non-modifier keydown)
                    if is_down && UNDO_ARMED.load(Ordering::SeqCst) {
                        use windows::Win32::UI::Input::KeyboardAndMouse::*;
                        let is_modifier = kb.vkCode == VK_LMENU.0 as u32
                            || kb.vkCode == VK_RMENU.0 as u32
                            || kb.vkCode == VK_MENU.0 as u32
                            || kb.vkCode == VK_LCONTROL.0 as u32
                            || kb.vkCode == VK_RCONTROL.0 as u32
                            || kb.vkCode == VK_CONTROL.0 as u32
                            || kb.vkCode == VK_LSHIFT.0 as u32
                            || kb.vkCode == VK_RSHIFT.0 as u32
                            || kb.vkCode == VK_SHIFT.0 as u32;
                        if !is_modifier {
                            disarm_right_click_undo();
                        }
                    }

                    let match_primary = vk_matches_key(kb.vkCode, &cfg.hold_key);
                    let match_secondary = cfg.secondary_hold_key != "none"
                        && vk_matches_key(kb.vkCode, &cfg.secondary_hold_key);

                    if match_primary {
                        PRIMARY_HELD.store(is_down, Ordering::SeqCst);
                        if is_up {
                            if (cfg.hold_key == "alt" || cfg.hold_key == "right_alt")
                                && cfg.suppress_alt_menu
                                && TRIGGERED_DURING_ALT.swap(false, Ordering::SeqCst)
                            {
                                inject_alt_menu_suppressor();
                            }
                            if cfg.hold_key == "caps_lock"
                                && TRIGGERED_DURING_CAPS.swap(false, Ordering::SeqCst)
                            {
                                // Swallow CapsLock keyup after a selection gesture to keep Caps state intact
                                return windows::Win32::Foundation::LRESULT(1);
                            }
                        }
                    }

                    if match_secondary {
                        SECONDARY_HELD.store(is_down, Ordering::SeqCst);
                        if is_up
                            && (cfg.secondary_hold_key == "alt"
                                || cfg.secondary_hold_key == "right_alt")
                            && cfg.suppress_alt_menu
                            && TRIGGERED_DURING_ALT.swap(false, Ordering::SeqCst)
                        {
                            inject_alt_menu_suppressor();
                        }
                    }
                }
            }
        }
    }

    CallNextHookEx(None, n_code, w_param, l_param)
}

#[cfg(windows)]
unsafe extern "system" fn mouse_hook_proc(
    n_code: i32,
    w_param: windows::Win32::Foundation::WPARAM,
    l_param: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::*;

    if n_code >= 0 {
        let ms = *(l_param.0 as *const MSLLHOOKSTRUCT);
        // Ignore injected mouse events (0x01 = LLMHF_INJECTED)
        if ms.dwExtraInfo == SYNTHETIC_EXTRA_INFO || (ms.flags & 0x01) != 0 {
            return CallNextHookEx(None, n_code, w_param, l_param);
        }

        let msg = w_param.0 as u32;

        // Track XButton1 / XButton2 if configured as hold trigger
        if msg == WM_XBUTTONDOWN || msg == WM_XBUTTONUP {
            let xbutton = ((ms.mouseData >> 16) & 0xFFFF) as u16;
            let key_label = if xbutton == 1 {
                "mouse_x1"
            } else if xbutton == 2 {
                "mouse_x2"
            } else {
                ""
            };
            if let Some(lock) = SETTINGS.get() {
                let cfg = lock.read();
                if cfg.enabled && !key_label.is_empty() {
                    let is_down = msg == WM_XBUTTONDOWN;
                    if cfg.hold_key == key_label {
                        PRIMARY_HELD.store(is_down, Ordering::SeqCst);
                        return windows::Win32::Foundation::LRESULT(1);
                    }
                    if cfg.secondary_hold_key == key_label {
                        SECONDARY_HELD.store(is_down, Ordering::SeqCst);
                        return windows::Win32::Foundation::LRESULT(1);
                    }
                }
            }
        }

        // Intercept a single right-click immediately after in-place replace to perform 1-click undo
        if msg == WM_RBUTTONDOWN && is_right_click_undo_armed() {
            disarm_right_click_undo();
            SWALLOW_NEXT_RBUTTONUP.store(true, Ordering::SeqCst);
            if let Some(tx) = SENDER.get() {
                let _ = tx.send(HookEvent::RightClickUndo);
            }
            return windows::Win32::Foundation::LRESULT(1);
        }
        if msg == WM_RBUTTONUP && SWALLOW_NEXT_RBUTTONUP.swap(false, Ordering::SeqCst) {
            return windows::Win32::Foundation::LRESULT(1);
        }

        // Notify popup dismiss logic on any outside mouse button press
        if msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN {
            if let Some(tx) = SENDER.get() {
                let _ = tx.send(HookEvent::OutsideClick {
                    x: ms.pt.x,
                    y: ms.pt.y,
                });
            }
        }

        if let Some(lock) = SETTINGS.get() {
            let cfg = lock.read();
            if cfg.enabled {
                let primary_down = PRIMARY_HELD.load(Ordering::SeqCst);
                let secondary_down = SECONDARY_HELD.load(Ordering::SeqCst);
                let any_held = primary_down || secondary_down;

                match msg {
                    WM_LBUTTONDOWN => {
                        if any_held {
                            DRAGGING.store(true, Ordering::SeqCst);
                            DRAG_WAS_SECONDARY
                                .store(!primary_down && secondary_down, Ordering::SeqCst);
                            DRAG_START_X.store(ms.pt.x, Ordering::SeqCst);
                            DRAG_START_Y.store(ms.pt.y, Ordering::SeqCst);
                        }
                    }
                    WM_LBUTTONUP => {
                        if DRAGGING.swap(false, Ordering::SeqCst) {
                            let sx = DRAG_START_X.load(Ordering::SeqCst);
                            let sy = DRAG_START_Y.load(Ordering::SeqCst);
                            let dist = (ms.pt.x - sx).abs() + (ms.pt.y - sy).abs();
                            let now = now_ms();
                            let prev_ms = LAST_CLICK_MS.swap(now, Ordering::SeqCst);
                            let prev_x = LAST_CLICK_X.swap(ms.pt.x, Ordering::SeqCst);
                            let prev_y = LAST_CLICK_Y.swap(ms.pt.y, Ordering::SeqCst);

                            let is_drag = cfg.enable_drag_select && dist >= cfg.drag_min_distance_px;
                            let is_double_click = cfg.enable_double_click_select
                                && now.saturating_sub(prev_ms) <= 480
                                && (ms.pt.x - prev_x).abs() <= 10
                                && (ms.pt.y - prev_y).abs() <= 10;

                            if (is_drag || is_double_click) && (any_held || dist >= cfg.drag_min_distance_px) {
                                let use_secondary = DRAG_WAS_SECONDARY.load(Ordering::SeqCst);
                                let active_key = if use_secondary {
                                    cfg.secondary_hold_key.clone()
                                } else {
                                    cfg.hold_key.clone()
                                };

                                if active_key == "alt" || active_key == "right_alt" {
                                    TRIGGERED_DURING_ALT.store(true, Ordering::SeqCst);
                                }
                                if active_key == "caps_lock" {
                                    TRIGGERED_DURING_CAPS.store(true, Ordering::SeqCst);
                                }

                                let target_override = if use_secondary {
                                    Some(cfg.secondary_target.clone())
                                } else {
                                    None
                                };

                                if let Some(tx) = SENDER.get() {
                                    let _ = tx.send(HookEvent::SelectionTriggered {
                                        cursor_x: ms.pt.x,
                                        cursor_y: ms.pt.y,
                                        target_override,
                                        held_key: active_key,
                                    });
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    CallNextHookEx(None, n_code, w_param, l_param)
}

#[cfg(windows)]
unsafe fn run_windows_hook_loop() {
    use windows::Win32::UI::WindowsAndMessaging::*;

    let kb_hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook_proc), None, 0);
    let ms_hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), None, 0);

    if kb_hook.is_err() || ms_hook.is_err() {
        eprintln!("CrystalTranslate: failed to install Windows low-level hooks");
        return;
    }

    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }

    if let Ok(h) = kb_hook {
        let _ = UnhookWindowsHookEx(h);
    }
    if let Ok(h) = ms_hook {
        let _ = UnhookWindowsHookEx(h);
    }
}
