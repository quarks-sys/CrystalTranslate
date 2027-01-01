import { AppConfig, ForeignLang, HoldTriggerKey, SimplifiedTargetMode, TargetLang } from "./types";

export const HOLD_KEY_OPTIONS: { value: HoldTriggerKey; label: string; description: string }[] = [
  { value: "alt", label: "Alt（推荐）", description: "选中文字后按一下就翻译" },
  { value: "right_alt", label: "右 Alt", description: "只用键盘右边的 Alt" },
  { value: "ctrl", label: "Ctrl", description: "左右两边的 Ctrl 都可以" },
  { value: "right_ctrl", label: "右 Ctrl", description: "只用键盘右边的 Ctrl" },
  { value: "caps_lock", label: "CapsLock", description: "按住它拖选文字；单按仍然切换大小写" },
  { value: "mouse_x1", label: "鼠标后退侧键", description: "按住它拖选文字" },
  { value: "mouse_x2", label: "鼠标前进侧键", description: "按住它拖选文字" },
  { value: "f2", label: "F2", description: "按住它拖选文字" },
  { value: "backquote", label: "反引号 `", description: "数字 1 左边的键，按住它拖选文字" },
  { value: "shift", label: "Shift", description: "按住它拖选文字，会从光标处开始选" },
];

/** What Chinese can be translated into, besides Traditional Chinese. */
const FOREIGN: { value: "en" | ForeignLang; label: string }[] = [
  { value: "en", label: "英文" },
  { value: "ja", label: "日文" },
  { value: "ko", label: "韩文" },
  { value: "fr", label: "法文" },
  { value: "de", label: "德文" },
  { value: "es", label: "西班牙文" },
  { value: "pt", label: "葡萄牙文" },
  { value: "it", label: "意大利文" },
  { value: "ru", label: "俄文" },
  { value: "vi", label: "越南文" },
  { value: "th", label: "泰文" },
];

const [ENGLISH, ...OTHER_FOREIGN] = FOREIGN;

export const CHINESE_TARGETS: { value: SimplifiedTargetMode; label: string }[] = [
  ENGLISH,
  { value: "zh-Hant", label: "繁体中文" },
  ...OTHER_FOREIGN,
];

export const ALL_TARGETS: { value: TargetLang; label: string }[] = [
  { value: "zh-TW", label: "繁体" },
  { value: "zh-Hans", label: "简体" },
  ...FOREIGN,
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
  ...Object.fromEntries(FOREIGN.map((l) => [l.value, l.label])),
  all: "全部语言",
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
