//! Light around the input box of any program while its text is translated in place.
//! It runs on its own thread and only decorates: nothing waits for it, and it never takes focus.

pub mod paint;
#[cfg(windows)]
mod overlay;
#[cfg(windows)]
mod place;

use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;

const PREPARED: u8 = 0;
const WANTED: u8 = 1;
const FINISHED: u8 = 2;
const CANCELLED: u8 = 3;

/// A new translation takes over from the light of the one before
static LATEST: AtomicU64 = AtomicU64::new(0);

/// Dropping it lets the light finish its turn and fade, or never appear if `show` was not called.
pub struct Light {
    state: Arc<AtomicU8>,
}

impl Light {
    /// Start looking for the input box. Must be called while the text is still selected.
    pub fn prepare(hwnd: isize, color: &str) -> Self {
        let state = Arc::new(AtomicU8::new(PREPARED));
        let id = LATEST.fetch_add(1, Ordering::SeqCst) + 1;
        #[cfg(windows)]
        {
            let (state, tint) = (state.clone(), paint::parse_color(color));
            let _ = std::thread::Builder::new()
                .name("crystal-light".into())
                .spawn(move || overlay::run(hwnd, tint, &state, || LATEST.load(Ordering::SeqCst) == id));
        }
        #[cfg(not(windows))]
        let _ = (hwnd, color, id);
        Self { state }
    }

    /// There really is something to translate
    pub fn show(&self) {
        self.state.store(WANTED, Ordering::SeqCst);
    }
}

impl Drop for Light {
    fn drop(&mut self) {
        let next = if self.state.load(Ordering::SeqCst) == WANTED { FINISHED } else { CANCELLED };
        self.state.store(next, Ordering::SeqCst);
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Shows the light around whatever has focus, without any key press or translation:
    /// cargo test --lib light::tests -- --ignored --nocapture
    #[test]
    #[ignore]
    fn shows_around_the_focused_box() {
        use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
        let front = || unsafe { GetForegroundWindow() }.0 as isize;
        let before = front();
        let place = place::find(windows::Win32::Foundation::HWND(before as *mut _));
        println!("{:?}", place.map(|p| p.rect));
        let light = Light::prepare(before, "colorful");
        light.show();
        std::thread::sleep(std::time::Duration::from_millis(1200));
        assert_eq!(front(), before, "the light must not take focus");
        drop(light);
        std::thread::sleep(std::time::Duration::from_millis(1200));
        assert_eq!(front(), before);
    }
}
