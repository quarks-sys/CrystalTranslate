use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppearanceConfig {
    /// "light", "dark" or "system". Empty in configs from before this setting existed;
    /// those keep following `dark_mode`.
    #[serde(default)]
    pub mode: String,
    /// What `mode` currently resolves to, kept up to date by the main window
    pub dark_mode: bool,
    pub sidebar_collapsed: bool,
    /// Light around the border while a translation is awaited
    pub waiting_light: bool,
    /// "colorful" or one color as "#rrggbb"
    pub waiting_light_color: String,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            mode: "system".into(),
            dark_mode: false,
            sidebar_collapsed: false,
            waiting_light: true,
            waiting_light_color: "colorful".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TriggerConfig {
    pub enabled: bool,
    pub hold_key: String,
    pub secondary_hold_key: String,
    pub secondary_target: String,
    pub enable_drag_select: bool,
    pub enable_double_click_select: bool,
    pub drag_min_distance_px: i32,
    pub suppress_alt_menu: bool,
    pub enable_select_then_hotkey: bool,
    pub select_then_hotkey: String,
    pub global_toggle_hotkey: String,
    pub capture_method: String,
    pub restore_clipboard: bool,
    pub direct_replace: bool,
    pub tap_hold_key_translate: bool,
    pub undo_hotkey: String,
    pub right_click_undo_replace: bool,
    pub right_click_undo_window_secs: u64,
    pub blacklist_processes: Vec<String>,
    pub disable_in_fullscreen: bool,
}

impl Default for TriggerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            hold_key: "alt".into(),
            secondary_hold_key: "none".into(),
            secondary_target: "zh-TW".into(),
            enable_drag_select: true,
            enable_double_click_select: true,
            drag_min_distance_px: 6,
            suppress_alt_menu: true,
            enable_select_then_hotkey: true,
            select_then_hotkey: "Alt+Q".into(),
            global_toggle_hotkey: "Ctrl+Alt+T".into(),
            capture_method: "uia_then_clipboard".into(),
            restore_clipboard: true,
            direct_replace: true,
            tap_hold_key_translate: true,
            undo_hotkey: "Ctrl+Z".into(),
            right_click_undo_replace: false,
            right_click_undo_window_secs: 12,
            blacklist_processes: vec![
                "KeePass.exe".into(),
                "1Password.exe".into(),
                "mstsc.exe".into(),
            ],
            disable_in_fullscreen: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RoutingConfig {
    pub simplified_target: String,
    pub english_target: String,
    pub traditional_target: String,
    pub other_target: String,
    pub traditional_variant: String,
    pub use_opencc_for_chinese_conversion: bool,
    pub opencc_regional_idioms: bool,
}

impl Default for RoutingConfig {
    fn default() -> Self {
        Self {
            simplified_target: "en".into(),
            english_target: "zh-Hans".into(),
            traditional_target: "zh-Hans".into(),
            other_target: "zh-Hans".into(),
            traditional_variant: "zh-TW".into(),
            use_opencc_for_chinese_conversion: true,
            opencc_regional_idioms: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LlmProviderConfig {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub temperature: f64,
    pub style: String,
    pub custom_prompt: String,
    pub stream: bool,
}

impl Default for LlmProviderConfig {
    fn default() -> Self {
        Self {
            base_url: "https://api.openai.com/v1".into(),
            api_key: String::new(),
            model: "gpt-4o-mini".into(),
            temperature: 0.2,
            style: "natural".into(),
            custom_prompt: String::new(),
            stream: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GeminiConfig {
    pub api_key: String,
    pub model: String,
    pub style: String,
    pub stream: bool,
}

impl Default for GeminiConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            model: "gemini-2.5-flash".into(),
            style: "natural".into(),
            stream: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OllamaConfig {
    pub endpoint: String,
    pub model: String,
    pub style: String,
    pub stream: bool,
}

impl Default for OllamaConfig {
    fn default() -> Self {
        Self {
            endpoint: "http://127.0.0.1:11434".into(),
            model: "hy-mt1.5-1.8b".into(),
            style: "natural".into(),
            stream: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EnginesConfig {
    pub primary_engine: String,
    pub compare_mode: bool,
    pub secondary_engine: String,
    pub enable_failover: bool,
    pub proxy_mode: String,
    pub custom_proxy_url: String,
    pub deepl_api_key: String,
    pub deepl_endpoint: String,
    pub bing_azure_key: String,
    pub bing_azure_region: String,
    pub openai: LlmProviderConfig,
    pub gemini: GeminiConfig,
    pub ollama: OllamaConfig,
}

impl Default for EnginesConfig {
    fn default() -> Self {
        Self {
            primary_engine: "auto_hybrid".into(),
            compare_mode: false,
            secondary_engine: "ollama".into(),
            enable_failover: true,
            proxy_mode: "system".into(),
            custom_proxy_url: String::new(),
            deepl_api_key: String::new(),
            deepl_endpoint: "https://api-free.deepl.com/v2/translate".into(),
            bing_azure_key: String::new(),
            bing_azure_region: "global".into(),
            openai: LlmProviderConfig::default(),
            gemini: GeminiConfig::default(),
            ollama: OllamaConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GeneralConfig {
    pub autostart: bool,
    pub start_minimized_to_tray: bool,
    pub close_to_tray: bool,
    pub popup_width: u32,
    pub popup_auto_hide_on_blur: bool,
    pub popup_show_source: bool,
    pub popup_font_size: u32,
    pub save_history: bool,
    pub max_history_items: usize,
    pub play_sound_on_copy: bool,
    /// The practice box was completed or skipped
    pub onboarded: bool,
    /// The "still running in the tray" notice was shown
    pub tray_hint_shown: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            autostart: false,
            start_minimized_to_tray: false,
            close_to_tray: true,
            popup_width: 400,
            popup_auto_hide_on_blur: true,
            popup_show_source: true,
            popup_font_size: 14,
            save_history: true,
            max_history_items: 500,
            play_sound_on_copy: false,
            onboarded: false,
            tray_hint_shown: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub trigger: TriggerConfig,
    pub routing: RoutingConfig,
    pub engines: EnginesConfig,
    pub general: GeneralConfig,
    pub appearance: AppearanceConfig,
}

pub fn resolve_data_dir(default_app_data: PathBuf) -> (PathBuf, bool) {
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            if exe_dir.join("portable.flag").exists() || exe_dir.join("user_data").exists() {
                let portable_dir = exe_dir.join("user_data");
                let _ = fs::create_dir_all(&portable_dir);
                return (portable_dir, true);
            }
        }
    }
    let _ = fs::create_dir_all(&default_app_data);
    (default_app_data, false)
}

/// Other programs may save the file with a byte order mark, which JSON does not allow
fn parse_json(raw: &str) -> Option<serde_json::Value> {
    serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()
}

/// Take every setting that is still valid, so one bad value does not reset all the others.
/// The flag tells whether something had to be dropped.
fn salvage(value: &serde_json::Value) -> (AppConfig, bool) {
    if let Ok(cfg) = serde_json::from_value(value.clone()) {
        return (cfg, false);
    }
    fn merge(
        root: &mut serde_json::Value,
        path: &mut Vec<String>,
        found: &serde_json::Value,
    ) {
        let pointer = format!("/{}", path.join("/"));
        let target = if path.is_empty() { Some(&mut *root) } else { root.pointer_mut(&pointer) };
        let Some(slot) = target else { return };
        if let (true, Some(fields)) = (slot.is_object(), found.as_object()) {
            for (name, value) in fields {
                path.push(name.clone());
                merge(root, path, value);
                path.pop();
            }
            return;
        }
        let old = std::mem::replace(slot, found.clone());
        if serde_json::from_value::<AppConfig>(root.clone()).is_err() {
            if let Some(slot) = root.pointer_mut(&pointer) {
                *slot = old;
            }
        }
    }
    let mut root = serde_json::to_value(AppConfig::default()).unwrap_or_default();
    merge(&mut root, &mut Vec::new(), value);
    (serde_json::from_value(root).unwrap_or_default(), true)
}

/// Returns the settings and, if the file was damaged, a message for the user.
/// A damaged file is kept as `config.broken.json` and never silently overwritten.
pub fn load_config(data_dir: &Path) -> (AppConfig, Option<String>) {
    let path = data_dir.join("config.json");
    if !path.exists() {
        let cfg = AppConfig::default();
        let _ = save_config_to_disk(data_dir, &cfg);
        return (cfg, None);
    }
    // Antivirus or backup software can hold the file for a moment
    let mut bytes = fs::read(&path);
    for _ in 0..10 {
        if bytes.is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        bytes = fs::read(&path);
    }
    let raw = bytes.map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let (cfg, message) = match parse_json(&raw).filter(|v| v.is_object()) {
        Some(value) => match salvage(&value) {
            (cfg, false) => (cfg, None),
            (cfg, true) => (cfg, Some("设置文件有几项损坏，已改回默认，其余设置都保留")),
        },
        None => {
            let backup = fs::read_to_string(data_dir.join("config.backup.json")).ok();
            match backup.as_deref().and_then(parse_json).filter(|v| v.is_object()) {
                Some(value) => (salvage(&value).0, Some("设置文件损坏，已用上次的备份恢复")),
                None => (AppConfig::default(), Some("设置文件损坏，已恢复默认设置")),
            }
        }
    };
    if message.is_some() {
        if fs::copy(&path, data_dir.join("config.broken.json")).is_ok() {
            let _ = save_config_to_disk(data_dir, &cfg);
        }
    } else if raw.contains("\"themeId\"") {
        // Saving drops the old theme and wallpaper settings, so keep one copy of them
        let backup = data_dir.join("config.backup.json");
        if !backup.exists() {
            let _ = fs::copy(&path, backup);
        }
    }
    (cfg, message.map(|m| format!("{m}。损坏的原文件存为 config.broken.json")))
}

/// Settings that another program (the install script) wrote while the app is running
pub fn read_changed_config(data_dir: &Path, current: &AppConfig) -> Option<AppConfig> {
    let raw = fs::read_to_string(data_dir.join("config.json")).ok()?;
    let cfg: AppConfig = serde_json::from_value(parse_json(&raw)?).ok()?;
    let same = serde_json::to_value(&cfg).ok()? == serde_json::to_value(current).ok()?;
    (!same).then_some(cfg)
}

/// Keep the current settings as the one backup, before they are reset
pub fn backup_config(data_dir: &Path) -> Result<(), String> {
    fs::copy(data_dir.join("config.json"), data_dir.join("config.backup.json"))
        .map(|_| ())
        .map_err(|e| format!("备份设置失败，没有恢复默认: {e}"))
}

pub fn save_config_to_disk(data_dir: &Path, cfg: &AppConfig) -> Result<(), String> {
    use std::io::Write;
    static SAVING: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
    let _saving = SAVING.lock();

    fs::create_dir_all(data_dir).map_err(|e| format!("无法创建配置目录: {e}"))?;
    let path = data_dir.join("config.json");
    let tmp = data_dir.join("config.json.tmp");
    let json = serde_json::to_string_pretty(cfg).map_err(|e| format!("序列化配置失败: {e}"))?;
    // Flush before renaming, or a power cut can leave an empty file
    fs::File::create(&tmp)
        .and_then(|mut f| f.write_all(json.as_bytes()).and_then(|_| f.sync_all()))
        .map_err(|e| format!("写入临时配置失败: {e}"))?;
    let mut renamed = fs::rename(&tmp, &path);
    for _ in 0..10 {
        if renamed.is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
        renamed = fs::rename(&tmp, &path);
    }
    renamed.map_err(|e| format!("替换配置文件失败: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);
    impl Dir {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("crystal-cfg-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn write(&self, name: &str, text: impl AsRef<[u8]>) {
            fs::write(self.0.join(name), text).unwrap();
        }
        fn read(&self, name: &str) -> String {
            fs::read_to_string(self.0.join(name)).unwrap()
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn custom() -> AppConfig {
        let mut cfg = AppConfig::default();
        cfg.trigger.undo_hotkey = "Ctrl+Shift+Z".into();
        cfg.engines.openai.api_key = "my-key".into();
        cfg
    }

    #[test]
    fn byte_order_mark_keeps_all_settings() {
        let dir = Dir::new();
        dir.write("config.json", format!("\u{feff}{}", serde_json::to_string(&custom()).unwrap()));
        let (cfg, message) = load_config(&dir.0);
        assert_eq!(cfg.trigger.undo_hotkey, "Ctrl+Shift+Z");
        assert_eq!(cfg.engines.openai.api_key, "my-key");
        assert_eq!(message, None);
    }

    #[test]
    fn one_bad_value_does_not_reset_the_rest() {
        let dir = Dir::new();
        let mut value = serde_json::to_value(custom()).unwrap();
        value["trigger"]["dragMinDistancePx"] = "很多".into();
        value["general"] = 5.into();
        value["unknown"] = true.into();
        dir.write("config.json", value.to_string());
        let (cfg, message) = load_config(&dir.0);
        assert_eq!(cfg.trigger.undo_hotkey, "Ctrl+Shift+Z");
        assert_eq!(cfg.engines.openai.api_key, "my-key");
        assert_eq!(cfg.trigger.drag_min_distance_px, 6);
        assert!(message.is_some());
        assert!(dir.read("config.broken.json").contains("很多"));
        assert_eq!(load_config(&dir.0).1, None, "the repaired file must load cleanly");
    }

    #[test]
    fn unreadable_file_is_kept_and_backup_used() {
        let full = serde_json::to_string(&custom()).unwrap();
        let cut: String = full.chars().take(full.chars().count() / 2).collect();
        for bad in [cut.as_str(), "", "\0\0\0\0", "[]", "null"] {
            let dir = Dir::new();
            dir.write("config.json", bad);
            let (cfg, message) = load_config(&dir.0);
            assert_eq!(cfg.trigger.undo_hotkey, "Ctrl+Z");
            assert!(message.is_some());
            assert_eq!(dir.read("config.broken.json"), bad);

            dir.write("config.json", bad);
            dir.write("config.backup.json", &full);
            assert_eq!(load_config(&dir.0).0.trigger.undo_hotkey, "Ctrl+Shift+Z");
        }
    }

    #[test]
    fn parallel_saves_never_leave_a_broken_file() {
        let dir = Dir::new();
        std::thread::scope(|scope| {
            for n in 0..8 {
                let path = &dir.0;
                scope.spawn(move || {
                    let mut cfg = custom();
                    cfg.trigger.drag_min_distance_px = n + 4;
                    for _ in 0..5 {
                        save_config_to_disk(path, &cfg).unwrap();
                    }
                });
            }
        });
        let (cfg, message) = load_config(&dir.0);
        assert_eq!(message, None);
        assert_eq!(cfg.trigger.undo_hotkey, "Ctrl+Shift+Z");
    }

    #[test]
    fn notices_changes_by_other_programs() {
        let dir = Dir::new();
        let cfg = custom();
        save_config_to_disk(&dir.0, &cfg).unwrap();
        assert!(read_changed_config(&dir.0, &cfg).is_none());
        let mut other = cfg.clone();
        other.engines.ollama.model = "new-model".into();
        dir.write("config.json", serde_json::to_string(&other).unwrap());
        let changed = read_changed_config(&dir.0, &cfg).unwrap();
        assert_eq!(changed.engines.ollama.model, "new-model");
        dir.write("config.json", "{ half");
        assert!(read_changed_config(&dir.0, &cfg).is_none());
    }
}
