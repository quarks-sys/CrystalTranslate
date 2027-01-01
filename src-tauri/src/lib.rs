pub mod capture;
pub mod config;
pub mod diagnosis;
pub mod engines;
pub mod hook;
pub mod lang;
pub mod light;
pub mod replace;
pub mod resources;
pub mod storage;
pub mod system;
pub mod update;
pub mod window;

use crate::config::{
    backup_config, load_config, read_changed_config, resolve_data_dir, save_config_to_disk, AppConfig,
};
use crate::engines::{run_translation, Request, TranslationResponse};
use crate::hook::{
    arm_undo, disarm_undo, set_hook_enabled, start_global_hooks,
    update_hook_settings, HookEvent,
};
use crate::lang::detect_language;
use crate::resources::{
    build_ai_install_prompt, get_resource_environment, install_optional_resource, ResourceEnvInfo,
};
use crate::storage::{GlossaryItem, HistoryRecord, StatsSummary, Storage};
use crate::window::manager::{open_main_in_background, open_popup, page_ready};
use crate::window::popup::{
    apply_win11_window_polish, hide_popup, is_point_inside_popup, is_popup_pinned,
    is_popup_visible, popup_outside_click_ready, resize_popup_preserve_anchor,
    set_popup_pinned as set_popup_pinned_flag, show_popup_near_cursor,
};
use parking_lot::RwLock;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tokio::sync::mpsc::unbounded_channel;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct LastReplaceRecord {
    pub original_text: String,
    pub translated_text: String,
    pub target_hwnd: isize,
}

pub struct AppState {
    pub config: RwLock<AppConfig>,
    pub data_dir: PathBuf,
    pub storage: Arc<Storage>,
    pub tray: RwLock<Option<TrayIcon>>,
    pub tray_toggle_item: RwLock<Option<CheckMenuItem<tauri::Wry>>>,
    /// English and Traditional Chinese
    pub tray_languages: [CheckMenuItem<tauri::Wry>; 2],
    pub last_source_hwnd: RwLock<isize>,
    pub last_replace: RwLock<Option<LastReplaceRecord>>,
    /// Shortcuts that another program already uses
    pub shortcut_problems: RwLock<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PopupPayload {
    pub request_id: String,
    pub source_text: String,
    pub detected_lang: String,
    pub detected_label: String,
    pub target_mode: String,
    pub source_app: Option<String>,
    pub cursor_x: i32,
    pub cursor_y: i32,
    pub pinned: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineTestResult {
    pub ok: bool,
    pub latency_ms: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PracticeEvent {
    /// "working", "done" or "failed"
    pub stage: String,
    pub message: String,
}

pub fn emit_practice(app: &AppHandle, stage: &str, message: &str) {
    let _ = app.emit(
        "crystal://practice",
        PracticeEvent {
            stage: stage.into(),
            message: message.into(),
        },
    );
}

fn load_tray_icon(active: bool) -> Option<Image<'static>> {
    let bytes: &[u8] = if active {
        include_bytes!("../icons/tray-active.png")
    } else {
        include_bytes!("../icons/tray-paused.png")
    };
    Image::from_bytes(bytes).ok()
}

fn sync_tray_visuals(state: &AppState, enabled: bool) {
    if let Some(item) = state.tray_toggle_item.read().as_ref() {
        let _ = item.set_checked(enabled);
        let _ = item.set_text(if enabled {
            "划词翻译：已开启"
        } else {
            "划词翻译：已暂停"
        });
    }
    if let Some(tray) = state.tray.read().as_ref() {
        if let Some(img) = load_tray_icon(enabled) {
            let _ = tray.set_icon(Some(img));
        }
        let tip = if enabled {
            "晶译"
        } else {
            "晶译（已暂停）"
        };
        let _ = tray.set_tooltip(Some(tip));
    }
}

/// "both" only adds Traditional Chinese to the card
fn becomes_english(simplified_target: &str) -> bool {
    matches!(simplified_target, "en" | "both")
}

fn sync_tray_language(state: &AppState, simplified_target: &str) {
    let [english, traditional] = &state.tray_languages;
    let _ = english.set_checked(becomes_english(simplified_target));
    let _ = traditional.set_checked(simplified_target == "zh-Hant");
}

/// A closed window looks like a closed program, so say once that it keeps running
pub(crate) fn show_tray_hint_once(app: &AppHandle) {
    let state = app.state::<AppState>();
    let updated = {
        let mut guard = state.config.write();
        if guard.general.tray_hint_shown {
            return;
        }
        guard.general.tray_hint_shown = true;
        let _ = save_config_to_disk(&state.data_dir, &guard);
        guard.clone()
    };
    let _ = app.emit("crystal://config-updated", &updated);
    let _ = app
        .notification()
        .builder()
        .title("晶译仍在托盘运行")
        .body("划词翻译继续可用。要完全退出，请右键屏幕右下角的托盘图标，选「彻底退出」。")
        .show();
}

fn notify(app: &AppHandle, message: &str) {
    let _ = app.notification().builder().title("晶译").body(message).show();
}

/// Registers the shortcuts of the settings. Runs on its own: removing a shortcut from inside its own
/// handler would wait for itself forever.
fn apply_global_shortcuts(app: &AppHandle) {
    static APPLYING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _applying = APPLYING.lock().await;
        let trigger = app.state::<AppState>().config.read().trigger.clone();
        let shortcuts = app.global_shortcut();
        let _ = shortcuts.unregister_all();
        let mut problems = Vec::new();

        let toggle = trigger.global_toggle_hotkey.trim();
        if !toggle.is_empty() {
            let handled = shortcuts.on_shortcut(toggle, |app, _, event| {
                if event.state == ShortcutState::Pressed {
                    let enabled = app.state::<AppState>().config.read().trigger.enabled;
                    let _ = set_enabled(app, !enabled);
                }
            });
            if handled.is_err() {
                problems.push(toggle.to_string());
            }
        }

        // While paused, other programs can use the key
        let card = trigger.select_then_hotkey.trim();
        if trigger.enabled && trigger.enable_select_then_hotkey && !card.is_empty() {
            let handled = shortcuts.on_shortcut(card, |app, _, event| {
                if event.state == ShortcutState::Pressed {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move { open_card_for_selection(&app).await });
                }
            });
            if handled.is_err() {
                problems.push(card.to_string());
            }
        }

        if !problems.is_empty() {
            eprintln!("[shortcut] used by another program: {}", problems.join(", "));
        }
        *app.state::<AppState>().shortcut_problems.write() = problems.clone();
        let _ = app.emit("crystal://shortcut-problems", problems);
    });
}

async fn open_card_for_selection(app: &AppHandle) {
    if trigger_capture_and_popup(app, None, None).await {
        return;
    }
    let ignored = {
        let state = app.state::<AppState>();
        let trigger = &state.config.read().trigger;
        capture::should_ignore_foreground(&capture::get_foreground_info(), trigger)
    };
    if !ignored {
        notify(app, "没有取到选中的文字，请先选中再按快捷键");
    }
}

/// The one place that pauses or resumes translating
fn set_enabled(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    {
        let mut config = state.config.write();
        config.trigger.enabled = enabled;
        save_config_to_disk(&state.data_dir, &config)?;
    }
    set_hook_enabled(enabled);
    sync_tray_visuals(&state, enabled);
    apply_global_shortcuts(app);
    let _ = app.emit("crystal://enabled-changed", enabled);
    Ok(())
}

async fn trigger_capture_and_popup(
    app: &AppHandle,
    cursor_override: Option<(i32, i32)>,
    target_override: Option<String>,
) -> bool {
    let state = app.state::<AppState>();
    let cfg = state.config.read().clone();
    if !cfg.trigger.enabled {
        return false;
    }

    let cfg_for_capture = cfg.trigger.clone();
    let captured = tokio::task::spawn_blocking(move || {
        capture::capture_selected_text(&cfg_for_capture)
    })
    .await
    .ok()
    .flatten();

    let Some(cap) = captured else {
        return false;
    };

    *state.last_source_hwnd.write() = cap.source_hwnd;
    let (cx, cy) = cursor_override.unwrap_or_else(current_cursor_pos);
    present_popup_with_text(app, cap.text, Some(cap.source_app), target_override, cx, cy).await;
    true
}

fn current_cursor_pos() -> (i32, i32) {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_ok() {
            return (pt.x, pt.y);
        }
    }
    (480, 320)
}

async fn present_popup_with_text(
    app: &AppHandle,
    text: String,
    source_app: Option<String>,
    target_override: Option<String>,
    cx: i32,
    cy: i32,
) {
    let state = app.state::<AppState>();
    let cfg = state.config.read().clone();
    let detected = detect_language(&text);
    let req_id = Uuid::new_v4().to_string();

    let target_mode = target_override.unwrap_or_else(|| "auto".to_string());
    let payload = PopupPayload {
        request_id: req_id,
        source_text: text,
        detected_lang: detected.as_code().to_string(),
        detected_label: detected.label_zh().to_string(),
        target_mode,
        source_app,
        cursor_x: cx,
        cursor_y: cy,
        pinned: is_popup_pinned(),
    };

    let payload = serde_json::to_value(&payload).unwrap_or_default();
    open_popup(app, payload, |popup| {
        show_popup_near_cursor(popup, cx, cy, cfg.general.popup_width.clamp(340, 560), 230);
    })
    .await;
}

#[tauri::command]
fn get_config(state: State<'_, AppState>) -> AppConfig {
    state.config.read().clone()
}

#[tauri::command]
fn save_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    save_config_to_disk(&state.data_dir, &config)?;
    apply_config(&app, &state, &config);
    Ok(config)
}

/// Saves the old settings first; the caller then saves the defaults
#[tauri::command]
fn backup_settings(state: State<'_, AppState>) -> Result<(), String> {
    backup_config(&state.data_dir)
}

/// Pick up settings that the install script writes while the app is running
fn watch_config_file(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let path = app.state::<AppState>().data_dir.join("config.json");
        let modified = || std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let mut seen = modified();
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            let now = modified();
            if now == seen {
                continue;
            }
            seen = now;
            let state = app.state::<AppState>();
            let current = state.config.read().clone();
            if let Some(config) = read_changed_config(&state.data_dir, &current) {
                apply_config(&app, &state, &config);
            }
        }
    });
}

fn apply_config(app: &AppHandle, state: &AppState, config: &AppConfig) {
    let previous = std::mem::replace(&mut *state.config.write(), config.clone());
    // Cached translations came from the old engine and language settings
    let affects_cache = |c: &AppConfig| {
        serde_json::to_string(&(&c.engines, &c.routing, c.general.save_history)).ok()
    };
    if affects_cache(&previous) != affects_cache(config) {
        state.storage.clear_cache();
    }

    update_hook_settings(&config.trigger);
    sync_tray_visuals(state, config.trigger.enabled);
    sync_tray_language(state, &config.routing.simplified_target);
    let shortcuts = |c: &AppConfig| {
        let t = &c.trigger;
        (
            t.enabled,
            t.enable_select_then_hotkey,
            t.select_then_hotkey.clone(),
            t.global_toggle_hotkey.clone(),
        )
    };
    if shortcuts(&previous) != shortcuts(config) {
        apply_global_shortcuts(app);
    }

    // Sync Windows 11 dark mode DWM polish
    if let Some(main_win) = app.get_webview_window("main") {
        apply_win11_window_polish(&main_win, config.appearance.dark_mode, false);
    }
    if let Some(popup_win) = app.get_webview_window("popup") {
        apply_win11_window_polish(&popup_win, config.appearance.dark_mode, true);
    }

    if previous.general.autostart != config.general.autostart {
        let autostart = app.autolaunch();
        let changed = if config.general.autostart { autostart.enable() } else { autostart.disable() };
        if let Err(e) = changed {
            eprintln!("[autostart] {e}");
        }
    }

    let _ = app.emit("crystal://config-updated", config);
    if previous.trigger.enabled != config.trigger.enabled {
        let _ = app.emit("crystal://enabled-changed", config.trigger.enabled);
    }
}

#[tauri::command]
fn set_global_enabled(app: AppHandle, enabled: bool) -> Result<bool, String> {
    set_enabled(&app, enabled).map(|_| enabled)
}

#[tauri::command]
fn get_shortcut_problems(state: State<'_, AppState>) -> Vec<String> {
    state.shortcut_problems.read().clone()
}

#[tauri::command]
async fn run_diagnosis(app: AppHandle) -> Vec<diagnosis::Check> {
    diagnosis::run(&app).await
}

#[tauri::command]
async fn list_running_apps() -> Vec<system::RunningApp> {
    tokio::task::spawn_blocking(system::running_apps).await.unwrap_or_default()
}

#[tauri::command]
async fn check_update(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<update::UpdateInfo, String> {
    let engines = state.config.read().engines.clone();
    update::check(&engines, &app.package_info().version.to_string()).await
}

#[tauri::command]
fn open_download_page(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url(update::DOWNLOAD_PAGE, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
async fn translate_text(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
    target_override: Option<String>,
    engine_override: Option<String>,
    source_app: Option<String>,
    record_history: Option<bool>,
    request_id: Option<String>,
) -> Result<TranslationResponse, String> {
    let cfg = state.config.read().clone();
    let request = Request {
        id: request_id,
        text: &text,
        target: target_override.as_deref(),
        engine: engine_override.as_deref(),
        source_app: source_app.as_deref().unwrap_or("晶译"),
        record_history: record_history.unwrap_or(true),
        compare: true,
        use_cache: true,
    };
    Ok(run_translation(&app, &cfg, &state.storage, request).await)
}

#[tauri::command]
fn get_history(
    state: State<'_, AppState>,
    query: String,
    favorites_only: bool,
    limit: usize,
) -> Result<Vec<HistoryRecord>, String> {
    state.storage.list_history(&query, favorites_only, limit)
}

#[tauri::command]
fn toggle_favorite(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    state.storage.toggle_favorite(&id)
}

#[tauri::command]
fn delete_history_item(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.storage.delete_history(&id)
}

#[tauri::command]
fn clear_history(state: State<'_, AppState>, keep_favorites: bool) -> Result<(), String> {
    state.storage.clear_history(keep_favorites)
}

#[tauri::command]
fn get_glossary(state: State<'_, AppState>) -> Result<Vec<GlossaryItem>, String> {
    state.storage.list_glossary()
}

#[tauri::command]
fn upsert_glossary_item(
    state: State<'_, AppState>,
    id: Option<String>,
    source_term: String,
    target_term: String,
    target_lang: String,
    note: String,
) -> Result<GlossaryItem, String> {
    state
        .storage
        .upsert_glossary(id, source_term, target_term, target_lang, note)
}

#[tauri::command]
fn delete_glossary_item(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.storage.delete_glossary(&id)
}

#[tauri::command]
fn get_stats(state: State<'_, AppState>) -> Result<StatsSummary, String> {
    state.storage.stats()
}

#[tauri::command]
fn clear_cache(state: State<'_, AppState>) {
    state.storage.clear_cache();
}

#[tauri::command]
async fn test_engine_connection(
    app: AppHandle,
    state: State<'_, AppState>,
    engine_id: String,
) -> Result<EngineTestResult, String> {
    let cfg = state.config.read().clone();
    let sample = if engine_id == "opencc" { "鼠标和内存" } else { "Good morning" };
    let target = if engine_id == "opencc" { "zh-TW" } else { "zh-Hans" };
    let request = Request {
        id: None,
        text: sample,
        target: Some(target),
        engine: Some(&engine_id),
        source_app: "",
        record_history: false,
        compare: false,
        use_cache: false,
    };
    let resp = run_translation(&app, &cfg, &state.storage, request).await;

    if let Some(first) = resp.results.first() {
        if let Some(err) = &first.error {
            Ok(EngineTestResult {
                ok: false,
                latency_ms: first.latency_ms,
                message: err.clone(),
            })
        } else {
            Ok(EngineTestResult {
                ok: true,
                latency_ms: first.latency_ms,
                message: format!("连接正常：{sample} → {}", first.translated_text),
            })
        }
    } else {
        Ok(EngineTestResult {
            ok: false,
            latency_ms: 0,
            message: "未返回测试结果".into(),
        })
    }
}

#[tauri::command]
async fn get_resource_env(state: State<'_, AppState>) -> Result<ResourceEnvInfo, String> {
    let ep = state.config.read().engines.ollama.endpoint.clone();
    Ok(get_resource_environment(&state.data_dir, &ep).await)
}

#[tauri::command]
async fn install_resource(
    app: AppHandle,
    state: State<'_, AppState>,
    resource_id: String,
) -> Result<(), String> {
    let data_dir = state.data_dir.to_string_lossy().to_string();
    install_optional_resource(app, resource_id, data_dir).await
}

#[tauri::command]
async fn get_ai_install_prompt(
    state: State<'_, AppState>,
    resource_ids: Vec<String>,
) -> Result<String, String> {
    let ep = state.config.read().engines.ollama.endpoint.clone();
    let env = get_resource_environment(&state.data_dir, &ep).await;
    Ok(build_ai_install_prompt(&env, &resource_ids))
}

#[tauri::command]
fn copy_to_clipboard(text: String) -> Result<(), String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    cb.set_text(text).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplaceUndoneEvent {
    pub original_text: String,
    pub via: String,
}

fn perform_undo_last_replace(app: &AppHandle, state: &AppState, via: &str) -> Result<bool, String> {
    disarm_undo();
    let rec = state.last_replace.write().take();
    let Some(record) = rec else {
        return Ok(false);
    };

    // With Ctrl+Z the target application has already undone the change itself
    if via != "native" {
        capture::clipboard::undo_in_window(record.target_hwnd)?;
    }
    let _ = app.emit(
        "crystal://replace-undone",
        ReplaceUndoneEvent {
            original_text: record.original_text,
            via: via.to_string(),
        },
    );
    Ok(true)
}

/// From the floating card: the card has the focus now, so go back to the window of the text first
#[tauri::command]
async fn replace_selection_with_text(
    state: State<'_, AppState>,
    original_text: String,
    translated_text: String,
) -> Result<(), String> {
    let target_hwnd = *state.last_source_hwnd.read();
    let trigger = state.config.read().trigger.clone();
    let text = translated_text.clone();
    let keep = trigger.restore_clipboard;
    tokio::task::spawn_blocking(move || {
        if !capture::clipboard::focus_window(target_hwnd) {
            return Err("原来的窗口不在了，请用「复制译文」".to_string());
        }
        if capture::is_terminal(&capture::get_foreground_info().process_name) {
            return Err("命令行窗口里不会自动粘贴，请用「复制译文」".to_string());
        }
        capture::clipboard::paste_text(&text, keep)
    })
    .await
    .map_err(|e| e.to_string())??;

    *state.last_replace.write() = Some(LastReplaceRecord {
        original_text,
        translated_text,
        target_hwnd,
    });
    arm_undo(trigger.right_click_undo_window_secs, target_hwnd);
    Ok(())
}

#[tauri::command]
async fn undo_last_replace(app: AppHandle, state: State<'_, AppState>) -> Result<bool, String> {
    perform_undo_last_replace(&app, &state, "button")
}

#[tauri::command]
fn hide_popup_window(app: AppHandle) {
    if let Some(popup) = app.get_webview_window("popup") {
        hide_popup(&popup);
    }
}

#[tauri::command]
fn resize_popup_window(app: AppHandle, width: u32, height: u32) {
    if let Some(popup) = app.get_webview_window("popup") {
        resize_popup_preserve_anchor(&popup, width.clamp(320, 580), height.clamp(120, 540));
    }
}

#[tauri::command]
fn set_practice_active(active: bool) {
    capture::set_practice_active(active);
}

#[tauri::command]
fn set_popup_pinned(pinned: bool) {
    set_popup_pinned_flag(pinned);
}

#[tauri::command]
fn open_main_with_text(app: AppHandle, text: String) {
    if let Some(popup) = app.get_webview_window("popup") {
        hide_popup(&popup);
    }
    open_main_in_background(&app, Some(text));
}

#[tauri::command]
async fn show_demo_popup(app: AppHandle, text: String) {
    let (cx, cy) = current_cursor_pos();
    present_popup_with_text(
        &app,
        text,
        Some("CrystalTranslate 演示".into()),
        None,
        cx,
        cy,
    )
    .await;
}

#[tauri::command]
fn open_data_folder(state: State<'_, AppState>) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(&state.data_dir)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // By default the window framework takes raw keyboard input while our window is focused,
        // and Windows then stops calling our keyboard hook, so the practice box would not react
        .device_event_filter(tauri::DeviceEventFilter::Always)
        // 1. Single instance MUST be first
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            open_main_in_background(app, None);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized".into()]),
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let default_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| PathBuf::from("."));
            let (data_dir, portable_mode) = resolve_data_dir(default_dir);
            let (initial_cfg, config_problem) = load_config(&data_dir);
            let (storage, storage_problem) = Storage::open_or_recover(&data_dir, portable_mode);
            let storage = Arc::new(storage);
            for problem in [config_problem, storage_problem].into_iter().flatten() {
                eprintln!("[startup] {problem}");
                let _ = app.notification().builder().title("晶译").body(problem).show();
            }

            // Build native System Tray
            let show_item = MenuItem::with_id(app, "show", "打开晶译", true, None::<&str>)?;
            let enabled = initial_cfg.trigger.enabled;
            let toggle_item = CheckMenuItem::with_id(
                app,
                "toggle_enabled",
                if enabled { "划词翻译：已开启" } else { "划词翻译：已暂停" },
                true,
                enabled,
                None::<&str>,
            )?;
            let target = initial_cfg.routing.simplified_target.as_str();
            let to_english =
                CheckMenuItem::with_id(app, "mode_en", "中文翻译成英文", true, becomes_english(target), None::<&str>)?;
            let to_traditional =
                CheckMenuItem::with_id(app, "mode_tw", "中文翻译成繁体", true, target == "zh-Hant", None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "彻底退出", true, None::<&str>)?;
            let separator = || PredefinedMenuItem::separator(app);
            let tray_menu = Menu::with_items(
                app,
                &[
                    &show_item,
                    &toggle_item,
                    &separator()?,
                    &to_english,
                    &to_traditional,
                    &separator()?,
                    &quit_item,
                ],
            )?;

            let initial_icon = load_tray_icon(initial_cfg.trigger.enabled)
                .or_else(|| app.default_window_icon().cloned())
                .expect("App icon missing");

            let tray = TrayIconBuilder::new()
                .icon(initial_icon)
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .tooltip(if enabled { "晶译" } else { "晶译（已暂停）" })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        open_main_in_background(app, None);
                    }
                })
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        open_main_in_background(app, None);
                    }
                    "toggle_enabled" => {
                        let enabled = app.state::<AppState>().config.read().trigger.enabled;
                        let _ = set_enabled(app, !enabled);
                    }
                    "mode_en" | "mode_tw" => {
                        let state = app.state::<AppState>();
                        let mut config = state.config.read().clone();
                        let target = if event.id.as_ref() == "mode_tw" { "zh-Hant" } else { "en" };
                        config.routing.simplified_target = target.into();
                        if save_config_to_disk(&state.data_dir, &config).is_ok() {
                            apply_config(app, &state, &config);
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;

            app.manage(AppState {
                config: RwLock::new(initial_cfg.clone()),
                data_dir,
                storage,
                tray: RwLock::new(Some(tray)),
                tray_toggle_item: RwLock::new(Some(toggle_item)),
                tray_languages: [to_english, to_traditional],
                last_source_hwnd: RwLock::new(0),
                last_replace: RwLock::new(None),
                shortcut_problems: RwLock::new(Vec::new()),
            });

            // Nothing is loaded when the app starts in the tray
            let in_tray = initial_cfg.general.start_minimized_to_tray
                || std::env::args().any(|a| a == "--minimized");
            if !in_tray {
                open_main_in_background(app.handle(), None);
            }

            watch_config_file(app.handle().clone());

            apply_global_shortcuts(app.handle());

            // The program may have moved since it was last registered
            if initial_cfg.general.autostart {
                let _ = app.autolaunch().enable();
            }

            // Start dedicated low-level Win32 hook engine
            let (tx, mut rx) = unbounded_channel::<HookEvent>();
            start_global_hooks(&initial_cfg.trigger, tx);

            let engines = initial_cfg.engines.clone();
            tauri::async_runtime::spawn(async move { engines::online::warm_up(&engines).await });

            let app_handle_hook = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                while let Some(ev) = rx.recv().await {
                    match ev {
                        HookEvent::SelectionTriggered {
                            cursor_x,
                            cursor_y,
                            target_override,
                            ..
                        } => {
                            let app_inner = app_handle_hook.clone();
                            tauri::async_runtime::spawn(async move {
                                let st = app_inner.state::<AppState>();
                                if st.config.read().trigger.direct_replace {
                                    replace::translate_in_place(&app_inner, target_override).await;
                                    return;
                                }
                                let practising = capture::get_foreground_info().is_self;
                                let shown = trigger_capture_and_popup(
                                    &app_inner,
                                    Some((cursor_x, cursor_y)),
                                    target_override,
                                )
                                .await;
                                if practising {
                                    if shown {
                                        emit_practice(&app_inner, "done", "");
                                    } else {
                                        emit_practice(
                                            &app_inner,
                                            "failed",
                                            "没有取到选中的文字，请先选中再按快捷键",
                                        );
                                    }
                                }
                            });
                        }
                        HookEvent::OutsideClick { x, y } => {
                            if is_popup_visible()
                                && !is_popup_pinned()
                                && popup_outside_click_ready()
                            {
                                let st = app_handle_hook.state::<AppState>();
                                if st.config.read().general.popup_auto_hide_on_blur {
                                    if let Some(popup) = app_handle_hook.get_webview_window("popup")
                                    {
                                        if !is_point_inside_popup(&popup, x, y) {
                                            hide_popup(&popup);
                                        }
                                    }
                                }
                            }
                        }
                        HookEvent::EscapePressed => {
                            if is_popup_visible() {
                                if let Some(popup) = app_handle_hook.get_webview_window("popup") {
                                    hide_popup(&popup);
                                }
                            }
                        }
                        HookEvent::HotkeyUndo { native } => {
                            let app_inner = app_handle_hook.clone();
                            tauri::async_runtime::spawn(async move {
                                let st = app_inner.state::<AppState>();
                                let via = if native { "native" } else { "hotkey" };
                                let _ = perform_undo_last_replace(&app_inner, &st, via);
                            });
                        }
                        HookEvent::SelectionLikely => {
                            let cfg = app_handle_hook.state::<AppState>().config.read().clone();
                            if cfg.appearance.waiting_light && cfg.trigger.direct_replace {
                                light::warm_up(capture::get_foreground_info().hwnd);
                            }
                            tauri::async_runtime::spawn(async move {
                                engines::online::warm_up(&cfg.engines).await
                            });
                        }
                        HookEvent::RightClickUndo => {
                            let app_inner = app_handle_hook.clone();
                            tauri::async_runtime::spawn(async move {
                                let st = app_inner.state::<AppState>();
                                let _ = perform_undo_last_replace(&app_inner, &st, "right_click");
                            });
                        }
                    }
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            backup_settings,
            set_global_enabled,
            translate_text,
            get_history,
            toggle_favorite,
            delete_history_item,
            clear_history,
            get_glossary,
            upsert_glossary_item,
            delete_glossary_item,
            get_stats,
            clear_cache,
            test_engine_connection,
            get_resource_env,
            install_resource,
            get_ai_install_prompt,
            copy_to_clipboard,
            replace_selection_with_text,
            undo_last_replace,
            hide_popup_window,
            resize_popup_window,
            set_popup_pinned,
            set_practice_active,
            open_main_with_text,
            show_demo_popup,
            open_data_folder,
            page_ready,
            get_shortcut_problems,
            run_diagnosis,
            list_running_apps,
            check_update,
            open_download_page,
        ])
        .build(tauri::generate_context!())
        .expect("error while running CrystalTranslate")
        .run(|_app, event| {
            // Releasing the last window must not end the app. Quitting from the tray has a code.
            if let tauri::RunEvent::ExitRequested { code: None, api, .. } = event {
                api.prevent_exit();
            }
        });
}
