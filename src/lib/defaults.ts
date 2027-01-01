import { AppConfig, HoldTriggerKey } from "./types";

export const HOLD_KEY_OPTIONS: { value: HoldTriggerKey; label: string; description: string }[] = [
  { value: "alt", label: "Alt（推荐）", description: "浏览器内可划选链接文字，已内置菜单栏误触屏蔽" },
  { value: "right_alt", label: "右 Alt", description: "仅右侧 Alt 键触发，不影响左 Alt 组合键" },
  { value: "ctrl", label: "Ctrl", description: "左/右 Ctrl 键按住配合鼠标划词" },
  { value: "right_ctrl", label: "右 Ctrl", description: "仅右侧 Ctrl 键触发" },
  { value: "shift", label: "Shift", description: "按住 Shift 拖拽选词触发" },
  { value: "caps_lock", label: "CapsLock（智能长按）", description: "按住划词时自动屏蔽大小写切换，单点保留原功能" },
  { value: "mouse_x1", label: "鼠标侧键 1 (后退键)", description: "单手按住鼠标侧键 + 左键拖选即译" },
  { value: "mouse_x2", label: "鼠标侧键 2 (前进键)", description: "单手按住鼠标前侧键 + 左键拖选即译" },
  { value: "backquote", label: "反引号键 ( ` )", description: "数字 1 左侧按键，左手小指轻松按住" },
  { value: "f2", label: "F2 功能键", description: "独立功能键触发，几乎零软件冲突" },
];

/** Keys that do nothing when pressed alone, so a single press can mean "translate". */
export function canTapHoldKey(key: HoldTriggerKey): boolean {
  return ["alt", "right_alt", "ctrl", "right_ctrl"].includes(key);
}

export function formatHoldKeyLabel(key: string): string {
  const found = HOLD_KEY_OPTIONS.find((k) => k.value === key);
  if (found) return found.label.replace(/（.*）|\(.*\)/g, "").trim();
  return key.toUpperCase();
}

const LANG_LABELS: Record<string, string> = {
  all: "全部语言",
  en: "英文",
  "zh-Hans": "简体",
  "zh-Hant": "繁体",
  "zh-TW": "繁体（台湾）",
  "zh-HK": "繁体（香港）",
  "zh-Neutral": "中文",
  both: "英文 + 繁体",
  other: "其他语言",
};

export function formatLang(code: string): string {
  return LANG_LABELS[code] ?? code;
}

export const DEFAULT_APP_CONFIG: AppConfig = {
  trigger: {
    enabled: true,
    holdKey: "alt",
    secondaryHoldKey: "none",
    secondaryTarget: "zh-TW",
    enableDragSelect: true,
    enableDoubleClickSelect: true,
    dragMinDistancePx: 6,
    suppressAltMenu: true,
    enableSelectThenHotkey: true,
    selectThenHotkey: "Alt+Q",
    globalToggleHotkey: "Ctrl+Alt+T",
    captureMethod: "uia_then_clipboard",
    restoreClipboard: true,
    directReplace: true,
    tapHoldKeyTranslate: true,
    undoHotkey: "Ctrl+Z",
    rightClickUndoReplace: false,
    rightClickUndoWindowSecs: 12,
    blacklistProcesses: ["KeePass.exe", "1Password.exe", "mstsc.exe"],
    disableInFullscreen: true,
  },
  routing: {
    simplifiedTarget: "en",
    englishTarget: "zh-Hans",
    traditionalTarget: "zh-Hans",
    otherTarget: "zh-Hans",
    traditionalVariant: "zh-TW",
    useOpenccForChineseConversion: true,
    openccRegionalIdioms: true,
  },
  engines: {
    primaryEngine: "auto_hybrid",
    compareMode: false,
    secondaryEngine: "ollama",
    enableFailover: true,
    proxyMode: "system",
    customProxyUrl: "",
    deeplApiKey: "",
    deeplEndpoint: "https://api-free.deepl.com/v2/translate",
    bingAzureKey: "",
    bingAzureRegion: "global",
    openai: {
      baseUrl: "https://api.openai.com/v1",
      apiKey: "",
      model: "gpt-4o-mini",
      temperature: 0.2,
      style: "natural",
      customPrompt: "",
      stream: true,
    },
    gemini: {
      apiKey: "",
      model: "gemini-2.5-flash",
      style: "natural",
      stream: true,
    },
    ollama: {
      endpoint: "http://127.0.0.1:11434",
      model: "hy-mt1.5-1.8b",
      style: "natural",
      stream: true,
    },
  },
  general: {
    autostart: false,
    startMinimizedToTray: false,
    closeToTray: true,
    popupWidth: 400,
    popupAutoHideOnBlur: true,
    popupShowSource: true,
    popupFontSize: 14,
    saveHistory: true,
    maxHistoryItems: 500,
    playSoundOnCopy: false,
    onboarded: false,
    trayHintShown: false,
  },
  appearance: {
    mode: "system",
    darkMode: false,
    sidebarCollapsed: false,
    waitingLight: true,
    waitingLightColor: "colorful",
  },
};
