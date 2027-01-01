//! Light around the input box of any program while its text is translated in place.
//! It runs on its own thread and only decorates: nothing waits for it, and it never takes focus.

pub mod paint;
#[cfg(windows)]
mod overlay;
#[cfg(windows)]
mod place;
#[cfg(windows)]
mod screen;

use std::sync::atomic::{AtomicIsize, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;

const PREPARED: u8 = 0;
const WANTED: u8 = 1;
const FINISHED: u8 = 2;
const CANCELLED: u8 = 3;

/// A new translation takes over from the light of the one before
static LATEST: AtomicU64 = AtomicU64::new(0);

/// Text was selected, so a translation may follow. Programs built on a browser need a moment before
/// they tell where their input box is, but only the first time.
pub fn warm_up(hwnd: isize) {
    static ASKED: AtomicIsize = AtomicIsize::new(0);
    if hwnd == 0 || ASKED.swap(hwnd, Ordering::SeqCst) == hwnd {
        return;
    }
    #[cfg(windows)]
    let _ = std::thread::Builder::new().name("crystal-light".into()).spawn(place::wake);
}

/// Dropping it lets the light finish its sweep and fade, or never appear if `show` was not called.
pub struct Light {
    state: Arc<AtomicU8>,
}

impl Light {
    /// Start looking for the input box.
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
        // Like the real program. Otherwise Windows scales everything we read from the screen.
        use windows::Win32::UI::HiDpi::*;
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        let front = || unsafe { GetForegroundWindow() }.0 as isize;
        let before = front();
        let place = place::find(windows::Win32::Foundation::HWND(before as *mut _));
        println!("{:?}", place.map(|p| (p.rect, p.radius, p.on_dark)));
        let light = Light::prepare(before, "colorful");
        light.show();
        // A longer time shows how it follows a box that changes
        let hold = std::env::var("LIGHT_MS").ok().and_then(|ms| ms.parse().ok()).unwrap_or(250);
        std::thread::sleep(std::time::Duration::from_millis(hold));
        assert_eq!(front(), before, "the light must not take focus");
        drop(light);
        std::thread::sleep(std::time::Duration::from_millis(1700));
        assert_eq!(front(), before);
    }
}
