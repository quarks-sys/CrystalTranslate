pub mod keys;

use crate::config::TriggerConfig;
use keys::{is_modifier_vk, parse_combo, pick_trigger, supports_tap, KeyCombo, TapTracker, Trigger};
use parking_lot::RwLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU32, AtomicU64, Ordering};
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
    /// Text was probably just selected, so a translation may follow
    SelectionLikely,
    RightClickUndo,
    /// `native` means the target application received Ctrl+Z and undoes by itself
    HotkeyUndo {
        native: bool,
    },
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
    pub tap_translate: bool,
    pub secondary_tap_translate: bool,
    pub right_click_undo: bool,
    pub undo_combo: Option<KeyCombo>,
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
            tap_translate: cfg.tap_hold_key_translate && supports_tap(&cfg.hold_key),
            secondary_tap_translate: cfg.tap_hold_key_translate
                && supports_tap(&cfg.secondary_hold_key),
            right_click_undo: cfg.right_click_undo_replace,
            undo_combo: parse_combo(&cfg.undo_hotkey),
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
static UNDO_TARGET_HWND: AtomicIsize = AtomicIsize::new(0);
static SWALLOW_NEXT_RBUTTONUP: AtomicBool = AtomicBool::new(false);
static SWALLOW_KEYUP_VK: AtomicU32 = AtomicU32::new(0);
static LAST_LEFT_UP_MS: AtomicU64 = AtomicU64::new(0);
static LEFT_DOWN_X: AtomicI32 = AtomicI32::new(0);
static LEFT_DOWN_Y: AtomicI32 = AtomicI32::new(0);
static INPUT_COUNT: AtomicU64 = AtomicU64::new(0);
static TAP: TapTracker = TapTracker::new();
/// When one of our hooks was last called, in milliseconds since Windows started
static LAST_CALLED: AtomicU32 = AtomicU32::new(0);
static RECOVERIES: AtomicU32 = AtomicU32::new(0);

/// Whether our hooks currently see what happens on the keyboard and mouse
#[cfg(windows)]
pub fn is_listening() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut input =
        LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, ..Default::default() };
    let known = unsafe { GetLastInputInfo(&mut input) }.as_bool();
    !known || !hooks_look_dead(input.dwTime, LAST_CALLED.load(Ordering::Relaxed))
}

/// How often the hooks had to be installed again since the start
pub fn recoveries() -> u32 {
    RECOVERIES.load(Ordering::Relaxed)
}

/// Windows drops a hook without telling us when it answered too late, for example while the
/// computer wakes up. From then on no key would work until the app is started again. The sign:
/// Windows got input that we never saw. The times wrap around after 49 days.
fn hooks_look_dead(last_input: u32, last_called: u32) -> bool {
    last_input.wrapping_sub(last_called) as i32 > 1500
}

/// Counts real key presses and mouse clicks. If it changes while a translation is running,
/// the selection may be gone and pasting would land in the wrong place.
pub fn input_count() -> u64 {
    INPUT_COUNT.load(Ordering::SeqCst)
}

/// Debug builds can accept simulated keys, so the whole flow can be tested end to end.
#[cfg(windows)]
fn accepts_simulated_input() -> bool {
    static ACCEPT: OnceLock<bool> = OnceLock::new();
    cfg!(debug_assertions)
        && *ACCEPT.get_or_init(|| std::env::var_os("CRYSTAL_TEST_INPUT").is_some())
}

fn current_epoch_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn arm_undo(window_secs: u64, target_hwnd: isize) {
    UNDO_TARGET_HWND.store(target_hwnd, Ordering::SeqCst);
    let until = current_epoch_ms().saturating_add(window_secs.clamp(3, 60) * 1000);
    UNDO_ARMED_UNTIL_MS.store(until, Ordering::SeqCst);
    UNDO_ARMED.store(true, Ordering::SeqCst);
}

pub fn disarm_undo() {
    UNDO_ARMED.store(false, Ordering::SeqCst);
    UNDO_ARMED_UNTIL_MS.store(0, Ordering::SeqCst);
}

pub fn is_undo_armed() -> bool {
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
    TAP.reset();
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

/// Whether Windows says the key is down right now. None for keys whose presses we may hold back
/// from Windows, and for the side buttons of the mouse: there only our own record counts.
#[cfg(windows)]
fn is_physically_down(key_name: &str) -> Option<bool> {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let vk = match key_name {
        "alt" => VK_MENU,
        "right_alt" => VK_RMENU,
        "ctrl" => VK_CONTROL,
        "right_ctrl" => VK_RCONTROL,
        "shift" => VK_SHIFT,
        "backquote" => VK_OEM_3,
        "f2" => VK_F2,
        _ => return None,
    };
    Some(unsafe { GetAsyncKeyState(vk.0 as i32) } as u16 & 0x8000 != 0)
}

/// A key release never reaches the hook while a program with administrator rights is in front,
/// the screen is locked or translation is paused. Without this check the key would count as held
/// from then on, and every selection would be translated.
fn still_held(held: &AtomicBool, physically_down: impl FnOnce() -> Option<bool>) -> bool {
    if held.load(Ordering::SeqCst) && physically_down() == Some(false) {
        held.store(false, Ordering::SeqCst);
    }
    held.load(Ordering::SeqCst)
}

/// Press an unassigned key and then release Alt. The caller must swallow the real Alt release:
/// injected input is queued behind it, and Windows opens the menu bar on a lone Alt release.
#[cfg(windows)]
fn release_alt_without_menu(alt_vk: u32) {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    const UNASSIGNED_VK: u16 = 0xE8;
    let key = |vk: u16, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: SYNTHETIC_EXTRA_INFO,
            },
        },
    };
    let alt_flags = if alt_vk == VK_RMENU.0 as u32 {
        KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY
    } else {
        KEYEVENTF_KEYUP
    };
    let inputs = [
        key(UNASSIGNED_VK, KEYBD_EVENT_FLAGS(0)),
        key(UNASSIGNED_VK, KEYEVENTF_KEYUP),
        key(alt_vk as u16, alt_flags),
    ];
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(windows)]
fn tap_caps_lock() {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_CAPITAL,
                wScan: 0x3A,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: SYNTHETIC_EXTRA_INFO,
            },
        },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(windows)]
fn current_mods() -> u8 {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let down = |vk: VIRTUAL_KEY| unsafe { GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000 != 0 };
    let mut mods = 0;
    if down(VK_CONTROL) {
        mods |= keys::MOD_CTRL;
    }
    if down(VK_MENU) {
        mods |= keys::MOD_ALT;
    }
    if down(VK_SHIFT) {
        mods |= keys::MOD_SHIFT;
    }
    if down(VK_LWIN) || down(VK_RWIN) {
        mods |= keys::MOD_WIN;
    }
    mods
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
fn mark_called() {
    let now = unsafe { windows::Win32::System::SystemInformation::GetTickCount() };
    LAST_CALLED.store(now, Ordering::Relaxed);
}

#[cfg(windows)]
unsafe extern "system" fn keyboard_hook_proc(
    n_code: i32,
    w_param: windows::Win32::Foundation::WPARAM,
    l_param: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::*;

    if n_code >= 0 {
        mark_called();
        let kb = *(l_param.0 as *const KBDLLHOOKSTRUCT);
        // Ignore our own injected events (0x10 = LLKHF_INJECTED)
        if kb.dwExtraInfo == SYNTHETIC_EXTRA_INFO
            || (kb.flags.0 & 0x10) != 0 && !accepts_simulated_input()
        {
            return CallNextHookEx(None, n_code, w_param, l_param);
        }

        let msg = w_param.0 as u32;
        let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

        if is_down && !is_modifier_vk(kb.vkCode) {
            INPUT_COUNT.fetch_add(1, Ordering::SeqCst);
        }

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
                    // Finish a custom undo shortcut whose key press was swallowed
                    if is_up
                        && kb.vkCode != 0
                        && SWALLOW_KEYUP_VK
                            .compare_exchange(kb.vkCode, 0, Ordering::SeqCst, Ordering::SeqCst)
                            .is_ok()
                    {
                        return windows::Win32::Foundation::LRESULT(1);
                    }

                    let mods = if is_down { current_mods() } else { 0 };
                    if is_down && !is_modifier_vk(kb.vkCode) && is_undo_armed() {
                        // Only the window that was just changed reacts; elsewhere the key is normal
                        let combo = cfg
                            .undo_combo
                            .filter(|c| c.vk == kb.vkCode && c.mods == mods)
                            .filter(|_| {
                                GetForegroundWindow().0 as isize
                                    == UNDO_TARGET_HWND.load(Ordering::SeqCst)
                            });
                        // Any other key means the user resumed typing
                        disarm_undo();
                        if let Some(combo) = combo {
                            let native = combo.is_native_undo();
                            if let Some(tx) = SENDER.get() {
                                let _ = tx.send(HookEvent::HotkeyUndo { native });
                            }
                            if !native {
                                SWALLOW_KEYUP_VK.store(kb.vkCode, Ordering::SeqCst);
                                return windows::Win32::Foundation::LRESULT(1);
                            }
                        }
                    }

                    let matching = |key: &'_ str| vk_matches_key(kb.vkCode, key);
                    let trigger = pick_trigger(
                        Some(cfg.hold_key.as_str()).filter(|k| matching(k)),
                        Some(cfg.secondary_hold_key.as_str()).filter(|k| matching(k)),
                    );
                    let Some(trigger) = trigger else {
                        if is_down {
                            TAP.other_key_down(kb.vkCode, mods);
                        }
                        return CallNextHookEx(None, n_code, w_param, l_param);
                    };
                    let (key, held, may_tap, target) = match trigger {
                        Trigger::Primary => {
                            (&cfg.hold_key, &PRIMARY_HELD, cfg.tap_translate, None)
                        }
                        Trigger::Secondary => (
                            &cfg.secondary_hold_key,
                            &SECONDARY_HELD,
                            cfg.secondary_tap_translate,
                            Some(&cfg.secondary_target),
                        ),
                    };

                    // After a missed release our record is stale, and this is a new press, not a repeat
                    let was_held = still_held(held, || is_physically_down(key));
                    held.store(is_down, Ordering::SeqCst);
                    if is_down && !was_held {
                        TAP.trigger_down(now_ms(), mods);
                    }
                    if is_up {
                        let is_alt = key == "alt" || key == "right_alt";
                        if TAP.trigger_up(now_ms()) && may_tap {
                            let mut pt = windows::Win32::Foundation::POINT::default();
                            let _ = GetCursorPos(&mut pt);
                            if let Some(tx) = SENDER.get() {
                                let _ = tx.send(HookEvent::SelectionTriggered {
                                    cursor_x: pt.x,
                                    cursor_y: pt.y,
                                    target_override: target.cloned(),
                                    held_key: key.clone(),
                                });
                            }
                            if is_alt {
                                TRIGGERED_DURING_ALT.store(true, Ordering::SeqCst);
                            }
                        }
                        if is_alt
                            && TRIGGERED_DURING_ALT.swap(false, Ordering::SeqCst)
                            && cfg.suppress_alt_menu
                        {
                            release_alt_without_menu(kb.vkCode);
                            return windows::Win32::Foundation::LRESULT(1);
                        }
                    }
                    if key == "caps_lock" {
                        // Windows switches the case on the key press, before we know whether a
                        // selection follows. So hold it back, and switch on release if none did.
                        if is_up && !TRIGGERED_DURING_CAPS.swap(false, Ordering::SeqCst) {
                            tap_caps_lock();
                        }
                        return windows::Win32::Foundation::LRESULT(1);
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
        mark_called();
        let ms = *(l_param.0 as *const MSLLHOOKSTRUCT);
        // Ignore injected mouse events (0x01 = LLMHF_INJECTED)
        if ms.dwExtraInfo == SYNTHETIC_EXTRA_INFO
            || (ms.flags & 0x01) != 0 && !accepts_simulated_input()
        {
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
        let right_click_undo = SETTINGS.get().is_some_and(|s| s.read().right_click_undo);
        if msg == WM_RBUTTONDOWN && right_click_undo && is_undo_armed() {
            disarm_undo();
            SWALLOW_NEXT_RBUTTONUP.store(true, Ordering::SeqCst);
            if let Some(tx) = SENDER.get() {
                let _ = tx.send(HookEvent::RightClickUndo);
            }
            return windows::Win32::Foundation::LRESULT(1);
        }
        if msg == WM_RBUTTONUP && SWALLOW_NEXT_RBUTTONUP.swap(false, Ordering::SeqCst) {
            return windows::Win32::Foundation::LRESULT(1);
        }

        // The side buttons go to another page in a browser
        if matches!(msg, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN) {
            INPUT_COUNT.fetch_add(1, Ordering::SeqCst);
        }
        if msg != WM_MOUSEMOVE {
            TAP.mouse_activity();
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
                match msg {
                    WM_LBUTTONDOWN => {
                        LEFT_DOWN_X.store(ms.pt.x, Ordering::SeqCst);
                        LEFT_DOWN_Y.store(ms.pt.y, Ordering::SeqCst);
                        let primary_down =
                            still_held(&PRIMARY_HELD, || is_physically_down(&cfg.hold_key));
                        let secondary_down = still_held(&SECONDARY_HELD, || {
                            is_physically_down(&cfg.secondary_hold_key)
                        });
                        let any_held = primary_down || secondary_down;
                        // Also forgets an earlier drag whose end was missed
                        DRAGGING.store(any_held, Ordering::SeqCst);
                        if any_held {
                            DRAG_WAS_SECONDARY
                                .store(!primary_down && secondary_down, Ordering::SeqCst);
                            DRAG_START_X.store(ms.pt.x, Ordering::SeqCst);
                            DRAG_START_Y.store(ms.pt.y, Ordering::SeqCst);
                        }
                    }
                    WM_LBUTTONUP => {
                        // A drag or double-click probably selected text; a plain click clears it
                        let moved = (ms.pt.x - LEFT_DOWN_X.load(Ordering::SeqCst)).abs()
                            + (ms.pt.y - LEFT_DOWN_Y.load(Ordering::SeqCst)).abs();
                        let double = now_ms()
                            .saturating_sub(LAST_LEFT_UP_MS.swap(now_ms(), Ordering::SeqCst))
                            <= 480;
                        let selected = moved >= cfg.drag_min_distance_px || double;
                        TAP.left_click_finished(selected);
                        if selected {
                            if let Some(tx) = SENDER.get() {
                                let _ = tx.send(HookEvent::SelectionLikely);
                            }
                        }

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

                            if is_drag || is_double_click {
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
struct Hooks {
    keyboard: windows::Win32::UI::WindowsAndMessaging::HHOOK,
    mouse: windows::Win32::UI::WindowsAndMessaging::HHOOK,
}

#[cfg(windows)]
impl Hooks {
    unsafe fn install() -> Option<Self> {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook_proc), None, 0).ok()?;
        match SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), None, 0) {
            Ok(mouse) => {
                mark_called();
                Some(Self { keyboard, mouse })
            }
            Err(_) => {
                let _ = UnhookWindowsHookEx(keyboard);
                None
            }
        }
    }
}

#[cfg(windows)]
impl Drop for Hooks {
    fn drop(&mut self) {
        use windows::Win32::UI::WindowsAndMessaging::UnhookWindowsHookEx;
        unsafe {
            let _ = UnhookWindowsHookEx(self.keyboard);
            let _ = UnhookWindowsHookEx(self.mouse);
        }
    }
}

#[cfg(windows)]
unsafe fn run_windows_hook_loop() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows::Win32::UI::WindowsAndMessaging::*;

    /// While a program with administrator rights is in front we never see its input. Installing
    /// again then does not help, but it is cheap, so it is only kept rare.
    const CHECK_EVERY_MS: u32 = 5000;
    const TRY_EVERY: std::time::Duration = std::time::Duration::from_secs(30);

    let mut hooks = Hooks::install();
    if hooks.is_none() {
        eprintln!("[hook] could not be installed, trying again");
    }
    SetTimer(None, 0, CHECK_EVERY_MS, None);
    let mut last_try: Option<std::time::Instant> = None;

    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        if msg.message == WM_TIMER {
            if cfg!(debug_assertions) && std::env::var_os("CRYSTAL_TEST_LOSE_HOOK").is_some() {
                std::env::remove_var("CRYSTAL_TEST_LOSE_HOOK");
                eprintln!("[hook] dropped for a test");
                hooks = None;
                continue;
            }
            let mut input = LASTINPUTINFO {
                cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
                ..Default::default()
            };
            let known = GetLastInputInfo(&mut input).as_bool();
            let dead = known && hooks_look_dead(input.dwTime, LAST_CALLED.load(Ordering::Relaxed));
            if (hooks.is_none() || dead) && last_try.is_none_or(|t| t.elapsed() >= TRY_EVERY) {
                last_try = Some(std::time::Instant::now());
                drop(hooks.take());
                hooks = Hooks::install();
                // Key releases may have been missed
                PRIMARY_HELD.store(false, Ordering::SeqCst);
                SECONDARY_HELD.store(false, Ordering::SeqCst);
                DRAGGING.store(false, Ordering::SeqCst);
                RECOVERIES.fetch_add(1, Ordering::Relaxed);
                eprintln!("[hook] installed again: {}", hooks.is_some());
            }
            continue;
        }
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notices_that_windows_dropped_the_hooks() {
        assert!(!hooks_look_dead(10_000, 10_000));
        assert!(!hooks_look_dead(10_900, 10_000), "the last event is just being handled");
        assert!(hooks_look_dead(20_000, 10_000));
        assert!(!hooks_look_dead(10_000, 20_000), "we saw something later than Windows reports");
        assert!(hooks_look_dead(5_000, u32::MAX - 1_000), "the clock wrapped around");
    }

    #[test]
    fn a_missed_key_release_does_not_keep_the_trigger_held() {
        let held = AtomicBool::new(true);
        assert!(still_held(&held, || Some(true)), "really held");
        assert!(!still_held(&held, || Some(false)), "release was missed");
        assert!(!still_held(&held, || Some(true)), "stays off until the next key press");

        let held = AtomicBool::new(true);
        assert!(still_held(&held, || None), "Windows cannot tell, trust our record");
    }
}
