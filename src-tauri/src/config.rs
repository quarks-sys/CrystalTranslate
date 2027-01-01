use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CustomImageAdjustments {
    pub data_url: String,
    pub scale: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub flip_x: bool,
    pub blur: f64,
    pub opacity: f64,
    pub brightness: f64,
    pub saturation: f64,
    pub veil_opacity: f64,
}

impl Default for CustomImageAdjustments {
    fn default() -> Self {
        Self {
            data_url: String::new(),
            scale: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            flip_x: false,
            blur: 0.0,
            opacity: 0.85,
            brightness: 1.0,
            saturation: 1.0,
            veil_opacity: 0.25,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppearanceConfig {
    pub theme_id: String,
    pub dark_mode: bool,
    pub custom_accent_hex: Option<String>,
    pub glass_enabled: bool,
    pub glass_scope: String,
    pub glass_opacity: f64,
    pub glass_blur: f64,
    pub radius_mode: String,
    pub motion_enabled: bool,
    pub sidebar_collapsed: bool,
    pub banner_feather: f64,
    pub custom_wallpaper: Option<CustomImageAdjustments>,
    pub custom_banner: Option<CustomImageAdjustments>,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            theme_id: "ink-orient".into(),
            dark_mode: false,
            custom_accent_hex: None,
            glass_enabled: true,
            glass_scope: "all".into(),
            glass_opacity: 0.34,
            glass_blur: 18.0,
            radius_mode: "refined".into(),
            motion_enabled: true,
            sidebar_collapsed: false,
            banner_feather: 46.0,
            custom_wallpaper: None,
            custom_banner: None,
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
    pub auto_replace_selection: bool,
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
            auto_replace_selection: false,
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

pub fn load_config(data_dir: &Path) -> AppConfig {
    let path = data_dir.join("config.json");
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
            return cfg;
        }
    }
    let cfg = AppConfig::default();
    let _ = save_config_to_disk(data_dir, &cfg);
    cfg
}

pub fn save_config_to_disk(data_dir: &Path, cfg: &AppConfig) -> Result<(), String> {
    fs::create_dir_all(data_dir).map_err(|e| format!("无法创建配置目录: {e}"))?;
    let path = data_dir.join("config.json");
    let tmp = data_dir.join("config.json.tmp");
    let json = serde_json::to_string_pretty(cfg).map_err(|e| format!("序列化配置失败: {e}"))?;
    fs::write(&tmp, json).map_err(|e| format!("写入临时配置失败: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("替换配置文件失败: {e}"))?;
    Ok(())
}
