export type AppearanceMode = "light" | "dark" | "system";

export interface AppearanceConfig {
  /** Empty in configs saved before this setting existed. */
  mode: AppearanceMode | "";
  darkMode: boolean;
  sidebarCollapsed: boolean;
  /** Light around the border while a translation is awaited. */
  waitingLight: boolean;
  /** "colorful" or one color as "#rrggbb". */
  waitingLightColor: string;
}

export type HoldTriggerKey =
  | "alt"
  | "right_alt"
  | "ctrl"
  | "right_ctrl"
  | "shift"
  | "caps_lock"
  | "mouse_x1"
  | "mouse_x2"
  | "backquote"
  | "f2";

export type ForeignLang = "ja" | "ko" | "fr" | "de" | "es" | "pt" | "it" | "ru" | "vi" | "th";
export type SimplifiedTargetMode = "en" | "zh-Hant" | "both" | ForeignLang;
export type TraditionalVariant = "zh-TW" | "zh-HK" | "zh-Hant";
export type TargetLang = "en" | "zh-Hans" | "zh-TW" | "zh-HK" | "zh-Hant" | "both" | ForeignLang;
export type DetectedLang = "zh-Hans" | "zh-Hant" | "zh-Neutral" | "en" | "other";

export type EngineId =
  | "auto_hybrid"
  | "google"
  | "bing"
  | "deepl"
  | "openai"
  | "gemini"
  | "ollama"
  | "opencc";

export type TranslationStyle =
  | "natural"
  | "academic"
  | "business"
  | "technical"
  | "taiwan_idiomatic";

export interface TriggerConfig {
  enabled: boolean;
  holdKey: HoldTriggerKey;
  secondaryHoldKey: HoldTriggerKey | "none";
  secondaryTarget: TargetLang;
  enableDragSelect: boolean;
  enableDoubleClickSelect: boolean;
  dragMinDistancePx: number;
  suppressAltMenu: boolean;
  enableSelectThenHotkey: boolean;
  selectThenHotkey: string;
  globalToggleHotkey: string;
  captureMethod: "uia_then_clipboard" | "clipboard_only";
  restoreClipboard: boolean;
  directReplace: boolean;
  tapHoldKeyTranslate: boolean;
  undoHotkey: string;
  rightClickUndoReplace: boolean;
  rightClickUndoWindowSecs: number;
  blacklistProcesses: string[];
  disableInFullscreen: boolean;
}

export interface RoutingConfig {
  simplifiedTarget: SimplifiedTargetMode;
  englishTarget: "zh-Hans" | "zh-TW" | "zh-HK" | "zh-Hant";
  traditionalTarget: "zh-Hans" | "en";
  traditionalVariant: TraditionalVariant;
  useOpenccForChineseConversion: boolean;
  openccRegionalIdioms: boolean;
}

export interface LlmProviderConfig {
  baseUrl: string;
  apiKey: string;
  model: string;
  temperature: number;
  style: TranslationStyle;
  customPrompt: string;
  stream: boolean;
}

export interface OllamaConfig {
  endpoint: string;
  model: string;
  style: TranslationStyle;
  stream: boolean;
}

export interface EnginesConfig {
  primaryEngine: EngineId;
  compareMode: boolean;
  secondaryEngine: EngineId;
  enableFailover: boolean;
  proxyMode: "system" | "none" | "custom";
  customProxyUrl: string;
  deeplApiKey: string;
  deeplEndpoint: string;
  bingAzureKey: string;
  bingAzureRegion: string;
  openai: LlmProviderConfig;
  gemini: {
    apiKey: string;
    model: string;
    style: TranslationStyle;
    stream: boolean;
  };
  ollama: OllamaConfig;
}

export interface GeneralConfig {
  autostart: boolean;
  startMinimizedToTray: boolean;
  closeToTray: boolean;
  popupWidth: number;
  popupAutoHideOnBlur: boolean;
  popupShowSource: boolean;
  popupFontSize: number;
  saveHistory: boolean;
  maxHistoryItems: number;
  onboarded: boolean;
  trayHintShown: boolean;
}

export interface AppConfig {
  trigger: TriggerConfig;
  routing: RoutingConfig;
  engines: EnginesConfig;
  general: GeneralConfig;
  appearance: AppearanceConfig;
}

export interface DictEntry {
  pos: string;
  terms: string[];
}

export interface EngineResult {
  engineId: string;
  engineLabel: string;
  targetLang: string;
  targetLabel: string;
  translatedText: string;
  phonetic?: string | null;
  dictEntries?: DictEntry[];
  latencyMs: number;
  fromCache: boolean;
  error?: string | null;
}

export interface TranslationResponse {
  requestId: string;
  sourceText: string;
  detectedLang: DetectedLang;
  detectedLabel: string;
  results: EngineResult[];
  historyId?: string | null;
  timestamp: number;
}

export interface ReplaceUndoneEvent {
  originalText: string;
  via: string;
}

export interface PopupPayload {
  requestId: string;
  sourceText: string;
  detectedLang: DetectedLang;
  detectedLabel: string;
  targetMode: TargetLang;
  sourceApp?: string | null;
  cursorX: number;
  cursorY: number;
  pinned: boolean;
}

export interface StreamChunkEvent {
  requestId: string;
  engineId: string;
  targetLang: string;
  fullText: string;
  done: boolean;
}

export interface HistoryRecord {
  id: string;
  sourceText: string;
  translatedText: string;
  detectedLang: string;
  targetLang: string;
  engineLabel: string;
  sourceApp: string;
  isFavorite: boolean;
  createdAt: number;
}

export interface GlossaryItem {
  id: string;
  sourceTerm: string;
  targetTerm: string;
  targetLang: string;
  note: string;
  createdAt: number;
}

export interface StatsSummary {
  todayCount: number;
  totalCount: number;
  favoriteCount: number;
  glossaryCount: number;
  cacheEntries: number;
  portableMode: boolean;
  dataDir: string;
}

export interface OptionalResourceItem {
  id: string;
  category: string;
  name: string;
  sizeLabel: string;
  vramRequirement: string;
  description: string;
  installed: boolean;
  requiresOllama: boolean;
  recommendedForGpu: boolean;
  cliCommand: string;
}

export interface ResourceEnvInfo {
  osLabel: string;
  gpuName: string;
  gpuVramGb: number;
  wingetAvailable: boolean;
  ollamaInstalled: boolean;
  ollamaRunning: boolean;
  ollamaEndpoint: string;
  /** Installed models that can be chosen. */
  models: string[];
  configPath: string;
  scriptPath: string;
  resources: OptionalResourceItem[];
}

export interface ResourceLogEvent {
  resourceId: string;
  line: string;
  status: "running" | "success" | "error";
}

export interface PracticeEvent {
  stage: "working" | "done" | "failed";
  message: string;
}

export interface DiagnosisCheck {
  title: string;
  status: "ok" | "warn" | "bad";
  message: string;
}

export interface RunningApp {
  processName: string;
  title: string;
  elevated: boolean;
}

export interface UpdateInfo {
  current: string;
  newer: string | null;
  prerelease: boolean;
}
