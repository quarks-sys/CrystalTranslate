//! The interface costs about 300 MB while loaded, so a window exists only while it is used.
//! Translating in place needs none of them.

use crate::window::popup::{apply_win11_window_polish, hide_popup, is_popup_visible};
use crate::{capture, show_tray_hint_once, AppState};
use parking_lot::Mutex;
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::{window::Color, AppHandle, Emitter, Manager, WebviewWindow, WebviewWindowBuilder};

/// Long enough for the page to save a setting that was changed just before closing,
/// and for reopening right away to be instant
const MAIN_KEEP: Duration = Duration::from_secs(10);
/// Looking up several words in a row should not reload the card each time
const POPUP_KEEP: Duration = Duration::from_secs(60);

struct Mailbox {
    ready: bool,
    pending: Option<Value>,
}

struct Page {
    label: &'static str,
    mailbox: Mutex<Mailbox>,
    /// Changes on every use, which cancels a planned release
    uses: AtomicU64,
}

impl Page {
    const fn new(label: &'static str) -> Self {
        Self {
            label,
            mailbox: Mutex::new(Mailbox { ready: false, pending: None }),
            uses: AtomicU64::new(0),
        }
    }

    /// A page that is still loading gets the message when it reports that it is ready.
    fn deliver(&self, app: &AppHandle, event: &str, message: Value) {
        let mut mailbox = self.mailbox.lock();
        if mailbox.ready {
            let _ = app.emit_to(self.label, event, message);
        } else {
            mailbox.pending = Some(message);
        }
    }

    fn page_ready(&self) -> Option<Value> {
        let mut mailbox = self.mailbox.lock();
        mailbox.ready = true;
        mailbox.pending.take()
    }

    fn reset(&self) {
        *self.mailbox.lock() = Mailbox { ready: false, pending: None };
    }
}

static MAIN: Page = Page::new("main");
static POPUP: Page = Page::new("popup");

/// Creating and releasing must not overlap
static CHANGING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Called by a page once it listens for events. Returns what it missed while loading.
#[tauri::command]
pub fn page_ready(window: WebviewWindow) -> Option<Value> {
    match window.label() {
        "main" => MAIN.page_ready(),
        "popup" => POPUP.page_ready(),
        _ => None,
    }
}

/// Must run in an async task: building a window inside an event handler deadlocks on Windows.
fn get_or_create(app: &AppHandle, page: &'static Page) -> Option<WebviewWindow> {
    page.uses.fetch_add(1, Ordering::SeqCst);
    if let Some(window) = app.get_webview_window(page.label) {
        return Some(window);
    }
    page.mailbox.lock().ready = false;
    let config = app.config().app.windows.iter().find(|w| w.label == page.label)?.clone();
    let dark = app.state::<AppState>().config.read().appearance.dark_mode;
    let is_popup = page.label == "popup";
    let mut builder = WebviewWindowBuilder::from_config(app, &config).ok()?;
    if !is_popup && dark {
        builder = builder.background_color(Color(0x13, 0x14, 0x16, 0xFF)); // no white flash
    }
    let window = match builder.build() {
        Ok(window) => window,
        Err(e) => {
            eprintln!("[window] cannot open {}: {e}", page.label);
            return None;
        }
    };
    apply_win11_window_polish(&window, dark, is_popup);

    let handle = window.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            if is_popup {
                hide_popup(&handle);
            } else {
                close_main(&handle);
            }
        }
    });
    Some(window)
}

pub async fn open_main(app: &AppHandle, prefill: Option<String>) {
    let _changing = CHANGING.lock().await;
    let Some(window) = get_or_create(app, &MAIN) else { return };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
    if let Some(text) = prefill {
        MAIN.deliver(app, "crystal://main-prefill", Value::String(text));
    }
}

pub fn open_main_in_background(app: &AppHandle, prefill: Option<String>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { open_main(&app, prefill).await });
}

/// Loads the card if needed, hands it the text, and lets `show` place it
pub async fn open_popup(app: &AppHandle, payload: Value, show: impl FnOnce(&WebviewWindow)) {
    let _changing = CHANGING.lock().await;
    let Some(window) = get_or_create(app, &POPUP) else { return };
    POPUP.deliver(app, "crystal://popup-trigger", payload);
    show(&window);
}

fn close_main(window: &WebviewWindow) {
    let app = window.app_handle().clone();
    let _ = window.hide();
    capture::set_practice_active(false);
    let keep_running = app.state::<AppState>().config.read().general.close_to_tray;
    if keep_running {
        show_tray_hint_once(&app);
        release_later(&app, &MAIN, MAIN_KEEP);
    } else {
        tauri::async_runtime::spawn(async move {
            // The page may still have to save the last change
            tokio::time::sleep(Duration::from_millis(1500)).await;
            app.exit(0);
        });
    }
}

pub fn release_popup_later(app: &AppHandle) {
    release_later(app, &POPUP, POPUP_KEEP);
}

fn release_later(app: &AppHandle, page: &'static Page, keep: Duration) {
    let app = app.clone();
    let planned = page.uses.fetch_add(1, Ordering::SeqCst) + 1;
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(keep).await;
        let _changing = CHANGING.lock().await;
        let Some(window) = app.get_webview_window(page.label) else { return };
        let in_use = if page.label == "popup" {
            is_popup_visible()
        } else {
            window.is_visible().unwrap_or(true)
        };
        if in_use || page.uses.load(Ordering::SeqCst) != planned {
            return;
        }
        page.reset();
        if window.destroy().is_err() {
            return;
        }
        // The label can be used again once the window is really gone
        for _ in 0..100 {
            if app.get_webview_window(page.label).is_none() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        eprintln!("[window] released {}", page.label);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loading_page_gets_only_the_latest_message_once() {
        let page = Page::new("test");
        for text in ["first", "second"] {
            page.mailbox.lock().pending = Some(text.into());
        }
        assert_eq!(page.page_ready(), Some("second".into()));
        assert_eq!(page.page_ready(), None);
        assert!(page.mailbox.lock().ready);
        page.reset();
        assert!(!page.mailbox.lock().ready);
    }
}
