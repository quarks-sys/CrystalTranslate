pub mod capture;
pub mod config;
pub mod engines;
pub mod hook;
pub mod lang;
pub mod replace;
pub mod resources;
pub mod storage;
pub mod window;

use crate::config::{
    backup_config, load_config, read_changed_config, resolve_data_dir, save_config_to_disk, AppConfig,
};
use crate::engines::llm::{probe_ollama_status, OllamaStatus};
use crate::engines::{run_translation, TranslationResponse};
use crate::hook::{
    arm_undo, disarm_undo, set_hook_enabled, start_global_hooks,
    update_hook_settings, HookEvent,
};
use crate::lang::detect_language;
use crate::resources::{
    build_ai_install_prompt, get_resource_environment, install_optional_resource, ResourceEnvInfo,
};
use crate::storage::{GlossaryItem, HistoryRecord, StatsSummary, Storage};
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
    pub last_source_hwnd: RwLock<isize>,
    pub last_replace: RwLock<Option<LastReplaceRecord>>,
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
            "全局划词翻译：已启用"
        } else {
            "全局划词翻译：已暂停"
        });
    }
    if let Some(tray) = state.tray.read().as_ref() {
        if let Some(img) = load_tray_icon(enabled) {
            let _ = tray.set_icon(Some(img));
        }
        let tip = if enabled {
            "CrystalTranslate · 晶译（全局划词监听中）"
        } else {
            "CrystalTranslate · 晶译（已暂停）"
        };
        let _ = tray.set_tooltip(Some(tip));
    }
}

/// A closed window looks like a closed program, so say once that it keeps running
fn show_tray_hint_once(app: &AppHandle) {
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

fn apply_global_shortcuts(app: &AppHandle, cfg: &AppConfig) {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();

    let toggle_hk = cfg.trigger.global_toggle_hotkey.trim().to_string();
    if !toggle_hk.is_empty() {
        let app_clone = app.clone();
        let _ = gs.on_shortcut(toggle_hk.as_str(), move |_app, _sc, event| {
            if event.state == ShortcutState::Pressed {
                let state = app_clone.state::<AppState>();
                let next_enabled = {
                    let mut guard = state.config.write();
                    guard.trigger.enabled = !guard.trigger.enabled;
                    let _ = save_config_to_disk(&state.data_dir, &guard);
                    guard.trigger.enabled
                };
                set_hook_enabled(next_enabled);
                sync_tray_visuals(&state, next_enabled);
                let _ = app_clone.emit("crystal://enabled-changed", next_enabled);
            }
        });
    }

    if cfg.trigger.enable_select_then_hotkey {
        let sel_hk = cfg.trigger.select_then_hotkey.trim().to_string();
        if !sel_hk.is_empty() {
            let app_clone = app.clone();
            let _ = gs.on_shortcut(sel_hk.as_str(), move |_app, _sc, event| {
                if event.state == ShortcutState::Pressed {
                    let app_inner = app_clone.clone();
                    tauri::async_runtime::spawn(async move {
                        trigger_capture_and_popup(&app_inner, None, None).await;
                    });
                }
            });
        }
    }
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
    present_popup_with_text(app, cap.text, Some(cap.source_app), target_override, cx, cy);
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

fn present_popup_with_text(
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
    };

    if let Some(popup) = app.get_webview_window("popup") {
        let _ = popup.emit("crystal://popup-trigger", &payload);
        show_popup_near_cursor(&popup, cx, cy, cfg.general.popup_width.clamp(340, 560), 230);
    }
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
    apply_global_shortcuts(app, config);

    // Sync Windows 11 dark mode DWM polish
    if let Some(main_win) = app.get_webview_window("main") {
        apply_win11_window_polish(&main_win, config.appearance.dark_mode, false);
    }
    if let Some(popup_win) = app.get_webview_window("popup") {
        apply_win11_window_polish(&popup_win, config.appearance.dark_mode, true);
    }

    // Sync autostart registration
    let autostart = app.autolaunch();
    if config.general.autostart {
        let _ = autostart.enable();
    } else {
        let _ = autostart.disable();
    }

    let _ = app.emit("crystal://config-updated", config);
    let _ = app.emit("crystal://enabled-changed", config.trigger.enabled);
}

#[tauri::command]
fn set_global_enabled(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<bool, String> {
    {
        let mut guard = state.config.write();
        guard.trigger.enabled = enabled;
        save_config_to_disk(&state.data_dir, &guard)?;
    }
    set_hook_enabled(enabled);
    sync_tray_visuals(&state, enabled);
    let _ = app.emit("crystal://enabled-changed", enabled);
    Ok(enabled)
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
) -> Result<TranslationResponse, String> {
    let cfg = state.config.read().clone();
    let resp = run_translation(
        &app,
        &cfg,
        &state.storage,
        None,
        &text,
        target_override.as_deref(),
        engine_override.as_deref(),
        source_app.as_deref().unwrap_or("CrystalTranslate"),
        record_history.unwrap_or(true),
    )
    .await;
    Ok(resp)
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
async fn check_ollama_status(
    state: State<'_, AppState>,
    endpoint: Option<String>,
) -> Result<OllamaStatus, String> {
    let ep = endpoint.unwrap_or_else(|| state.config.read().engines.ollama.endpoint.clone());
    Ok(probe_ollama_status(&ep).await)
}

#[tauri::command]
async fn test_engine_connection(
    app: AppHandle,
    state: State<'_, AppState>,
    engine_id: String,
) -> Result<EngineTestResult, String> {
    let cfg = state.config.read().clone();
    let sample = if engine_id == "opencc" {
        "鼠标软件与内存管理"
    } else {
        "Crystal Liquid Glass"
    };
    let target = if engine_id == "opencc" { "zh-TW" } else { "zh-Hans" };
    let resp = run_translation(
        &app,
        &cfg,
        &state.storage,
        None,
        sample,
        Some(target),
        Some(&engine_id),
        "ConnectionTest",
        false,
    )
    .await;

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
                message: format!("连通正常 · 示例输出：{}", first.translated_text),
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
        capture::clipboard::undo_paste_in_window(record.target_hwnd, &record.original_text)?;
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

#[tauri::command]
fn replace_selection_with_text(
    state: State<'_, AppState>,
    original_text: String,
    translated_text: String,
) -> Result<(), String> {
    let target_hwnd = *state.last_source_hwnd.read();
    let (restore_cb, undo_secs) = {
        let cfg = state.config.read();
        (
            cfg.trigger.restore_clipboard,
            cfg.trigger.right_click_undo_window_secs,
        )
    };

    capture::clipboard::focus_window(target_hwnd);
    capture::clipboard::paste_text(&translated_text, restore_cb)?;

    *state.last_replace.write() = Some(LastReplaceRecord {
        original_text,
        translated_text,
        target_hwnd,
    });

    arm_undo(undo_secs, target_hwnd);

    Ok(())
}

#[tauri::command]
fn undo_last_replace(app: AppHandle, state: State<'_, AppState>) -> Result<bool, String> {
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
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.unminimize();
        let _ = main_win.show();
        let _ = main_win.set_focus();
        let _ = main_win.emit("crystal://main-prefill", text);
    }
}

#[tauri::command]
fn show_demo_popup(app: AppHandle, text: String) {
    let (cx, cy) = current_cursor_pos();
    present_popup_with_text(
        &app,
        text,
        Some("CrystalTranslate 演示".into()),
        None,
        cx,
        cy,
    );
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
            if let Some(main_win) = app.get_webview_window("main") {
                let _ = main_win.unminimize();
                let _ = main_win.show();
                let _ = main_win.set_focus();
            }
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

            // Apply Windows 11 native rounded corners & non-focus-stealing style
            if let Some(main_win) = app.get_webview_window("main") {
                apply_win11_window_polish(&main_win, initial_cfg.appearance.dark_mode, false);
                let args: Vec<String> = std::env::args().collect();
                if initial_cfg.general.start_minimized_to_tray
                    || args.iter().any(|a| a == "--minimized")
                {
                    let _ = main_win.hide();
                }

                let app_handle_close = app.handle().clone();
                let win_clone = main_win.clone();
                main_win.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        let st = app_handle_close.state::<AppState>();
                        if st.config.read().general.close_to_tray {
                            let _ = win_clone.hide();
                            api.prevent_close();
                            show_tray_hint_once(&app_handle_close);
                        }
                    }
                });
            }

            if let Some(popup_win) = app.get_webview_window("popup") {
                apply_win11_window_polish(&popup_win, initial_cfg.appearance.dark_mode, true);
                let popup_clone = popup_win.clone();
                popup_win.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        hide_popup(&popup_clone);
                        api.prevent_close();
                    }
                });
            }

            // Build native System Tray
            let show_item = MenuItem::with_id(app, "show", "打开 CrystalTranslate 主控台", true, None::<&str>)?;
            let toggle_item = CheckMenuItem::with_id(
                app,
                "toggle_enabled",
                if initial_cfg.trigger.enabled {
                    "全局划词翻译：已启用"
                } else {
                    "全局划词翻译：已暂停"
                },
                true,
                initial_cfg.trigger.enabled,
                None::<&str>,
            )?;
            let mode_en = MenuItem::with_id(app, "mode_en", "简中默认目标 → 英文", true, None::<&str>)?;
            let mode_tw = MenuItem::with_id(app, "mode_tw", "简中默认目标 → 繁体中文", true, None::<&str>)?;
            let mode_both = MenuItem::with_id(app, "mode_both", "简中默认目标 → 英文 + 繁体双栏", true, None::<&str>)?;
            let demo_item = MenuItem::with_id(app, "demo_popup", "弹出示例悬浮译卡", true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "彻底退出", true, None::<&str>)?;

            let tray_menu = Menu::with_items(
                app,
                &[
                    &show_item,
                    &toggle_item,
                    &sep1,
                    &mode_en,
                    &mode_tw,
                    &mode_both,
                    &demo_item,
                    &sep2,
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
                .tooltip(if initial_cfg.trigger.enabled {
                    "CrystalTranslate · 晶译（全局划词监听中）"
                } else {
                    "CrystalTranslate · 晶译（已暂停）"
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.unminimize();
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                })
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.unminimize();
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "toggle_enabled" => {
                        let st = app.state::<AppState>();
                        let next = {
                            let mut guard = st.config.write();
                            guard.trigger.enabled = !guard.trigger.enabled;
                            let _ = save_config_to_disk(&st.data_dir, &guard);
                            guard.trigger.enabled
                        };
                        set_hook_enabled(next);
                        sync_tray_visuals(&st, next);
                        let _ = app.emit("crystal://enabled-changed", next);
                    }
                    "mode_en" | "mode_tw" | "mode_both" => {
                        let target = match event.id.as_ref() {
                            "mode_tw" => "zh-Hant",
                            "mode_both" => "both",
                            _ => "en",
                        };
                        let st = app.state::<AppState>();
                        let updated = {
                            let mut guard = st.config.write();
                            guard.routing.simplified_target = target.to_string();
                            let _ = save_config_to_disk(&st.data_dir, &guard);
                            guard.clone()
                        };
                        let _ = app.emit("crystal://config-updated", &updated);
                    }
                    "demo_popup" => {
                        let (cx, cy) = current_cursor_pos();
                        present_popup_with_text(
                            app,
                            "按住快捷键并选取文字，即刻享受丝滑液态玻璃划词翻译。".into(),
                            Some("CrystalTranslate 演示".into()),
                            None,
                            cx,
                            cy,
                        );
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
                last_source_hwnd: RwLock::new(0),
                last_replace: RwLock::new(None),
            });

            watch_config_file(app.handle().clone());

            // Register global shortcuts
            apply_global_shortcuts(app.handle(), &initial_cfg);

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
            check_ollama_status,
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running CrystalTranslate");
}
