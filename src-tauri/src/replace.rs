//! The main flow: the selected text turns into its translation in place, like an input method.

use crate::capture::{self, clipboard, uia};
use crate::engines::{run_translation, Request};
use crate::hook::{arm_undo, disarm_undo, input_count};
use crate::lang::{detect_language, router::direct_target};
use crate::light::Light;
use crate::{emit_practice, AppState, LastReplaceRecord};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

const MAX_CHARS: usize = 3000;

static BUSY: AtomicBool = AtomicBool::new(false);

struct BusyGuard;

impl Drop for BusyGuard {
    fn drop(&mut self) {
        clipboard::forget_kept();
        BUSY.store(false, Ordering::SeqCst);
    }
}

/// Whitespace around the selection must survive, or lines and words would be joined
fn split_whitespace(text: &str) -> (&str, &str, &str) {
    let core = text.trim();
    let start = text.len() - text.trim_start().len();
    (&text[..start], core, &text[start + core.len()..])
}

pub async fn translate_in_place(app: &AppHandle, target_override: Option<String>) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let _busy = BusyGuard;
    // Only the practice box gets this far in our own window, and it shows the outcome itself
    let practising = capture::get_foreground_info().is_self;
    match run(app, target_override).await {
        Ok(step) => eprintln!("[replace] {step}"),
        Err(message) => {
            eprintln!("[replace] stopped: {message}");
            if practising {
                emit_practice(app, "failed", &message);
                return;
            }
            let _ = app
                .notification()
                .builder()
                .title("晶译")
                .body(message)
                .show();
        }
    }
}

async fn run(app: &AppHandle, target_override: Option<String>) -> Result<String, String> {
    let state = app.state::<AppState>();
    let cfg = state.config.read().clone();
    let window = capture::get_foreground_info();
    if !cfg.trigger.enabled || capture::should_ignore_foreground(&window, &cfg.trigger) {
        return Ok(format!("skipped in {}", window.process_name));
    }
    if window.is_self {
        emit_practice(app, "working", "");
    }
    let inputs = input_count();
    let keep = cfg.trigger.restore_clipboard;
    // The practice box draws its own light. Dropping this one lets it finish its sweep.
    let light = (!window.is_self && cfg.appearance.waiting_light)
        .then(|| Light::prepare(window.hwnd, &cfg.appearance.waiting_light_color));
    let started = Instant::now();

    let ctrl_insert = capture::hosts_terminal(&window.process_name);
    let selected = blocking(move || {
        if uia::focus_is_password() {
            return Err("这是密码框，不会翻译".into());
        }
        clipboard::copy_selection(ctrl_insert, keep)
    })
    .await?
    .unwrap_or_default();
    let copied_ms = started.elapsed().as_millis();
    let (before, core, after) = split_whitespace(&selected);
    if core.is_empty() {
        return Err("没有取到选中的文字，请先选中再按快捷键".into());
    }
    if !core.chars().any(char::is_alphabetic) {
        return Err("选中的内容里没有要翻译的文字".into());
    }
    let chars = core.chars().count();
    if chars > MAX_CHARS {
        return Err(format!("选中了 {chars} 个字，一次最多 {MAX_CHARS} 个，请分段翻译"));
    }

    if let Some(light) = &light {
        light.show();
    }

    let target = target_override
        .filter(|t| t != "both")
        .unwrap_or_else(|| direct_target(detect_language(core), &cfg.routing));
    // Local and AI models can need a while to load; the online channels never should
    let online = matches!(
        cfg.engines.primary_engine.as_str(),
        "auto_hybrid" | "google" | "bing" | "deepl" | "opencc"
    );
    let limit = Duration::from_secs(if online { 10 } else { 50 });
    let request = Request {
        id: None,
        text: core,
        target: Some(&target),
        engine: None,
        source_app: &window.process_name,
        record_history: !window.is_self,
        compare: false, // only one translation can take the place of the text
        use_cache: true,
    };
    let translation = run_translation(app, &cfg, &state.storage, request);
    let response = tokio::time::timeout(limit, translation)
        .await
        .map_err(|_| "网络太慢，没有等到译文，原文没有改动。请检查网络后再试")?;
    let (translated, engine) = response
        .results
        .iter()
        .find(|r| r.error.is_none() && !r.translated_text.trim().is_empty())
        .map(|r| (r.translated_text.trim().to_string(), r.engine_label.clone()))
        .ok_or_else(|| {
            let reason = response.results.iter().find_map(|r| r.error.clone());
            format!("没有翻译，原文没有改动。{}", reason.unwrap_or_default())
        })?;
    let translated_ms = started.elapsed().as_millis();
    if translated == core {
        return Err("译文和原文相同，没有改动".into());
    }
    let replacement = format!("{before}{translated}{after}");

    let moved_on = input_count() != inputs || capture::get_foreground_info().hwnd != window.hwnd;
    if moved_on || capture::is_terminal(&window.process_name) {
        let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
        cb.set_text(clipboard::windows_lines(&translated)).map_err(|e| e.to_string())?;
        return Err("译文已复制，按 Ctrl+V 粘贴（没有直接替换，以免改错地方）".into());
    }

    *state.last_source_hwnd.write() = window.hwnd;
    *state.last_replace.write() = Some(LastReplaceRecord {
        original_text: selected.clone(),
        translated_text: translated,
        target_hwnd: window.hwnd,
    });
    // Armed before pasting: the user may press undo while the clipboard is still being restored
    arm_undo(cfg.trigger.right_click_undo_window_secs, window.hwnd);
    if let Err(message) = blocking(move || clipboard::paste_text(&replacement, keep)).await {
        // Nothing was replaced, so undoing would take back something the user did
        disarm_undo();
        *state.last_replace.write() = None;
        return Err(message);
    }
    if window.is_self {
        emit_practice(app, "done", "");
    }
    Ok(format!(
        "replaced in {}: copy {copied_ms} ms, translate {} ms ({engine})",
        window.process_name,
        translated_ms - copied_ms
    ))
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::split_whitespace;

    #[test]
    fn keeps_surrounding_whitespace() {
        assert_eq!(split_whitespace("  你好\r\n"), ("  ", "你好", "\r\n"));
        assert_eq!(split_whitespace("你好"), ("", "你好", ""));
        assert_eq!(split_whitespace(" \n"), (" \n", "", ""));
    }
}
