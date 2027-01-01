//! Pure key logic used by the low-level hook: shortcut parsing and tap-to-translate detection.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};

pub const MOD_CTRL: u8 = 1;
pub const MOD_ALT: u8 = 2;
pub const MOD_SHIFT: u8 = 4;
pub const MOD_WIN: u8 = 8;

const TAP_MAX_MS: u64 = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyCombo {
    pub mods: u8,
    pub vk: u32,
}

impl KeyCombo {
    /// The target application already undoes on Ctrl+Z, so it must receive the key itself.
    pub fn is_native_undo(&self) -> bool {
        self.mods == MOD_CTRL && self.vk == 0x5A
    }
}

/// Parse "Ctrl+Shift+Z" / "Alt+F4" style text. Returns None when empty or unusable.
pub fn parse_combo(text: &str) -> Option<KeyCombo> {
    let mut mods = 0;
    let mut vk = None;
    for part in text.split('+').map(|p| p.trim().to_ascii_uppercase()) {
        match part.as_str() {
            "CTRL" | "CONTROL" => mods |= MOD_CTRL,
            "ALT" => mods |= MOD_ALT,
            "SHIFT" => mods |= MOD_SHIFT,
            "WIN" | "SUPER" => mods |= MOD_WIN,
            key => {
                if vk.replace(key_to_vk(key)?).is_some() {
                    return None;
                }
            }
        }
    }
    let vk = vk?;
    let is_function_key = (0x70..=0x87).contains(&vk);
    if mods & !MOD_SHIFT == 0 && !is_function_key {
        return None; // would hijack ordinary typing
    }
    Some(KeyCombo { mods, vk })
}

fn key_to_vk(key: &str) -> Option<u32> {
    let bytes = key.as_bytes();
    if bytes.len() == 1 && bytes[0].is_ascii_alphanumeric() {
        return Some(bytes[0] as u32);
    }
    let n: u32 = key.strip_prefix('F')?.parse().ok()?;
    (1..=24).contains(&n).then(|| 0x6F + n)
}

pub fn is_modifier_vk(vk: u32) -> bool {
    matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
}

/// Keys whose lone tap has no typing side effect, so a tap may mean "translate".
pub fn supports_tap(hold_key: &str) -> bool {
    matches!(hold_key, "alt" | "right_alt" | "ctrl" | "right_ctrl")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Primary,
    Secondary,
}

/// Which trigger a key belongs to. "alt" also covers the right Alt key, so when both match,
/// the one that names a side wins. Otherwise "Alt" plus "right Alt" could never work together.
pub fn pick_trigger(primary: Option<&str>, secondary: Option<&str>) -> Option<Trigger> {
    match (primary, secondary) {
        (Some(p), Some(s)) if s.starts_with("right_") && !p.starts_with("right_") => {
            Some(Trigger::Secondary)
        }
        (Some(_), _) => Some(Trigger::Primary),
        (None, Some(_)) => Some(Trigger::Secondary),
        (None, None) => None,
    }
}

/// Remembers whether text was probably just selected, and whether the trigger key
/// was tapped alone. Without a recent selection a tap keeps its normal meaning.
/// Uses atomics because the low-level hook callbacks must never wait for a lock.
#[derive(Debug)]
pub struct TapTracker {
    selection_likely: AtomicBool,
    /// Time of the key press plus one; 0 means that no tap is in progress
    down_at: AtomicU64,
}

impl TapTracker {
    pub const fn new() -> Self {
        Self { selection_likely: AtomicBool::new(false), down_at: AtomicU64::new(0) }
    }

    pub fn trigger_down(&self, now_ms: u64, mods_before: u8) {
        self.down_at.store(if mods_before == 0 { now_ms + 1 } else { 0 }, SeqCst);
    }

    /// Returns true when this release completes a translate tap.
    pub fn trigger_up(&self, now_ms: u64) -> bool {
        let down_at = self.down_at.swap(0, SeqCst);
        self.selection_likely.load(SeqCst)
            && down_at != 0
            && (now_ms + 1).saturating_sub(down_at) <= TAP_MAX_MS
    }

    pub fn other_key_down(&self, vk: u32, mods: u8) {
        self.down_at.store(0, SeqCst);
        if is_modifier_vk(vk) {
            return;
        }
        let navigation = (0x21..=0x28).contains(&vk); // PageUp..Down, End, Home, arrows
        if mods & MOD_SHIFT != 0 && navigation || mods == MOD_CTRL && vk == 0x41 {
            self.selection_likely.store(true, SeqCst);
        } else if mods == MOD_CTRL && vk == 0x43 || mods & (MOD_ALT | MOD_WIN) != 0 {
            // Copying or a system shortcut leaves the selection alone
        } else {
            self.selection_likely.store(false, SeqCst);
        }
    }

    pub fn mouse_activity(&self) {
        self.down_at.store(0, SeqCst);
    }

    pub fn left_click_finished(&self, selected: bool) {
        self.down_at.store(0, SeqCst);
        self.selection_likely.store(selected, SeqCst);
    }

    pub fn reset(&self) {
        self.left_click_finished(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_combos() {
        let z = parse_combo("Ctrl+Z").unwrap();
        assert_eq!(z, KeyCombo { mods: MOD_CTRL, vk: 0x5A });
        assert!(z.is_native_undo());
        let other = parse_combo(" ctrl + shift + 1 ").unwrap();
        assert_eq!(other, KeyCombo { mods: MOD_CTRL | MOD_SHIFT, vk: 0x31 });
        assert!(!other.is_native_undo());
        assert_eq!(parse_combo("F2").unwrap().vk, 0x71);
        assert_eq!(parse_combo("F24").unwrap().vk, 0x87);
    }

    #[test]
    fn rejects_unusable_combos() {
        for bad in ["", "Z", "Shift+Z", "Ctrl", "Ctrl+Z+X", "Ctrl+F25", "Ctrl+撤"] {
            assert_eq!(parse_combo(bad), None, "{bad}");
        }
    }

    #[test]
    fn overlapping_trigger_keys_are_told_apart() {
        use Trigger::*;
        // Right Alt pressed
        assert_eq!(pick_trigger(Some("alt"), Some("right_alt")), Some(Secondary));
        assert_eq!(pick_trigger(Some("right_alt"), Some("alt")), Some(Primary));
        // Left Alt pressed
        assert_eq!(pick_trigger(Some("alt"), None), Some(Primary));
        assert_eq!(pick_trigger(None, Some("alt")), Some(Secondary));
        // The same key twice: the first setting wins
        assert_eq!(pick_trigger(Some("ctrl"), Some("ctrl")), Some(Primary));
        assert_eq!(pick_trigger(None, None), None);
    }

    fn selected() -> TapTracker {
        let t = TapTracker::new();
        t.left_click_finished(true);
        t
    }

    #[test]
    fn tap_after_selection_translates_and_can_repeat() {
        let t = selected();
        for start in [100, 1000] {
            t.trigger_down(start, 0);
            assert!(t.trigger_up(start + 120));
        }
    }

    #[test]
    fn tap_without_selection_is_left_alone() {
        let t = TapTracker::new();
        t.trigger_down(0, 0);
        assert!(!t.trigger_up(50));
        let t = selected();
        t.left_click_finished(false);
        t.trigger_down(0, 0);
        assert!(!t.trigger_up(50));
    }

    #[test]
    fn alt_tab_long_hold_and_combos_do_not_translate() {
        let t = selected();
        t.trigger_down(0, 0);
        t.other_key_down(0x09, MOD_ALT);
        assert!(!t.trigger_up(50));
        t.trigger_down(0, 0);
        assert!(!t.trigger_up(900));
        t.trigger_down(0, MOD_CTRL);
        assert!(!t.trigger_up(50));
        t.trigger_down(0, 0);
        t.mouse_activity();
        assert!(!t.trigger_up(50));
    }

    #[test]
    fn typing_clears_but_copy_keeps_selection() {
        let t = selected();
        t.other_key_down(0x43, MOD_CTRL);
        t.trigger_down(0, 0);
        assert!(t.trigger_up(50));
        t.other_key_down(0x42, 0);
        t.trigger_down(100, 0);
        assert!(!t.trigger_up(150));
    }

    #[test]
    fn keyboard_selection_counts() {
        let t = TapTracker::new();
        t.other_key_down(0x27, MOD_SHIFT);
        t.trigger_down(0, 0);
        assert!(t.trigger_up(50));
        t.reset();
        t.other_key_down(0x41, MOD_CTRL);
        t.trigger_down(0, 0);
        assert!(t.trigger_up(50));
    }
}
