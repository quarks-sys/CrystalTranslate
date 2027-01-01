import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  AppConfig,
  DiagnosisCheck,
  GlossaryItem,
  HistoryRecord,
  PopupPayload,
  PracticeEvent,
  ReplaceUndoneEvent,
  ResourceEnvInfo,
  ResourceLogEvent,
  RunningApp,
  StatsSummary,
  StreamChunkEvent,
  TargetLang,
  TranslationResponse,
  UpdateInfo,
} from "./types";

export const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/**
 * In packaged builds the page can load before the backend has finished starting, and the first
 * calls fail. Falling back to the defaults would overwrite the saved settings on the next change,
 * so keep asking for up to 10 seconds.
 */
export async function getConfig(): Promise<AppConfig> {
  for (let attempt = 1; ; attempt++) {
    try {
      return await invoke<AppConfig>("get_config");
    } catch (e) {
      if (attempt >= 100) throw e;
      await new Promise((resolve) => window.setTimeout(resolve, 100));
    }
  }
}

export async function saveConfig(config: AppConfig): Promise<AppConfig> {
  return invoke<AppConfig>("save_config", { config });
}

export async function setGlobalEnabled(enabled: boolean): Promise<boolean> {
  return invoke<boolean>("set_global_enabled", { enabled });
}

export async function translateText(params: {
  text: string;
  targetOverride?: TargetLang | null;
  engineOverride?: string | null;
  sourceApp?: string | null;
  recordHistory?: boolean;
  /** Comes back with streamed text, to tell it apart from other translations. */
  requestId?: string;
}): Promise<TranslationResponse> {
  return invoke<TranslationResponse>("translate_text", {
    text: params.text,
    targetOverride: params.targetOverride ?? null,
    engineOverride: params.engineOverride ?? null,
    sourceApp: params.sourceApp ?? null,
    recordHistory: params.recordHistory ?? true,
    requestId: params.requestId ?? null,
  });
}

export async function getHistory(params: {
  query?: string;
  favoritesOnly?: boolean;
  limit?: number;
}): Promise<HistoryRecord[]> {
  return invoke<HistoryRecord[]>("get_history", {
    query: params.query ?? "",
    favoritesOnly: params.favoritesOnly ?? false,
    limit: params.limit ?? 200,
  });
}

export async function toggleFavorite(id: string): Promise<boolean> {
  return invoke<boolean>("toggle_favorite", { id });
}

export async function deleteHistoryItem(id: string): Promise<void> {
  return invoke<void>("delete_history_item", { id });
}

export async function clearHistory(keepFavorites: boolean): Promise<void> {
  return invoke<void>("clear_history", { keepFavorites });
}

export async function getGlossary(): Promise<GlossaryItem[]> {
  return invoke<GlossaryItem[]>("get_glossary");
}

export async function upsertGlossaryItem(item: {
  id?: string | null;
  sourceTerm: string;
  targetTerm: string;
  targetLang: string;
  note: string;
}): Promise<GlossaryItem> {
  return invoke<GlossaryItem>("upsert_glossary_item", {
    id: item.id ?? null,
    sourceTerm: item.sourceTerm,
    targetTerm: item.targetTerm,
    targetLang: item.targetLang,
    note: item.note,
  });
}

export async function deleteGlossaryItem(id: string): Promise<void> {
  return invoke<void>("delete_glossary_item", { id });
}

export async function getStats(): Promise<StatsSummary> {
  return invoke<StatsSummary>("get_stats");
}

/** Keeps the current settings as config.backup.json */
export async function backupSettings(): Promise<void> {
  return invoke<void>("backup_settings");
}

export async function clearCache(): Promise<void> {
  return invoke<void>("clear_cache");
}

export async function testEngineConnection(engineId: string): Promise<{ ok: boolean; latencyMs: number; message: string }> {
  return invoke("test_engine_connection", { engineId });
}

export async function copyToClipboard(text: string): Promise<void> {
  return invoke<void>("copy_to_clipboard", { text });
}

export async function replaceSelectionWithText(
  originalText: string,
  translatedText: string
): Promise<void> {
  return invoke<void>("replace_selection_with_text", { originalText, translatedText });
}

export async function undoLastReplace(): Promise<boolean> {
  return invoke<boolean>("undo_last_replace");
}

export async function onReplaceUndone(
  cb: (ev: ReplaceUndoneEvent) => void
): Promise<UnlistenFn> {
  return listen<ReplaceUndoneEvent>("crystal://replace-undone", (e) => cb(e.payload));
}

export async function hidePopupWindow(): Promise<void> {
  return invoke<void>("hide_popup_window");
}

export async function resizePopupWindow(width: number, height: number): Promise<void> {
  return invoke<void>("resize_popup_window", { width, height });
}

/** While active, our own window reacts to the trigger like any other program. */
export async function setPracticeActive(active: boolean): Promise<void> {
  return invoke<void>("set_practice_active", { active });
}

export async function onPractice(cb: (ev: PracticeEvent) => void): Promise<UnlistenFn> {
  return listen<PracticeEvent>("crystal://practice", (e) => cb(e.payload));
}

export async function setPopupPinned(pinned: boolean): Promise<void> {
  return invoke<void>("set_popup_pinned", { pinned });
}

export async function openMainWithText(text: string): Promise<void> {
  return invoke<void>("open_main_with_text", { text });
}

export async function showDemoPopup(text: string): Promise<void> {
  return invoke<void>("show_demo_popup", { text });
}

export async function openDataFolder(): Promise<void> {
  return invoke<void>("open_data_folder");
}

export async function onPopupTrigger(cb: (payload: PopupPayload) => void): Promise<UnlistenFn> {
  return listen<PopupPayload>("crystal://popup-trigger", (e) => cb(e.payload));
}

export async function onStreamChunk(cb: (chunk: StreamChunkEvent) => void): Promise<UnlistenFn> {
  return listen<StreamChunkEvent>("crystal://stream-chunk", (e) => cb(e.payload));
}

export async function onConfigUpdated(cb: (config: AppConfig) => void): Promise<UnlistenFn> {
  return listen<AppConfig>("crystal://config-updated", (e) => cb(e.payload));
}

export async function onToggleStateChanged(cb: (enabled: boolean) => void): Promise<UnlistenFn> {
  return listen<boolean>("crystal://enabled-changed", (e) => cb(e.payload));
}

/** Call once the page listens for events. Returns the message that arrived while it was loading. */
export async function pageReady<T>(): Promise<T | null> {
  return invoke<T | null>("page_ready");
}

export async function onMainPrefillText(cb: (text: string) => void): Promise<UnlistenFn> {
  return listen<string>("crystal://main-prefill", (e) => cb(e.payload));
}

export async function getResourceEnv(): Promise<ResourceEnvInfo> {
  return invoke<ResourceEnvInfo>("get_resource_env");
}

export async function installResource(resourceId: string): Promise<void> {
  return invoke<void>("install_resource", { resourceId });
}

export async function getAiInstallPrompt(resourceIds: string[]): Promise<string> {
  return invoke<string>("get_ai_install_prompt", { resourceIds });
}

export async function onResourceLog(cb: (ev: ResourceLogEvent) => void): Promise<UnlistenFn> {
  return listen<ResourceLogEvent>("crystal://resource-log", (e) => cb(e.payload));
}

/** Shortcuts that another program already uses, as written in the settings. */
export async function getShortcutProblems(): Promise<string[]> {
  return invoke<string[]>("get_shortcut_problems");
}

export async function onShortcutProblems(cb: (shortcuts: string[]) => void): Promise<UnlistenFn> {
  return listen<string[]>("crystal://shortcut-problems", (e) => cb(e.payload));
}

export async function runDiagnosis(): Promise<DiagnosisCheck[]> {
  return invoke<DiagnosisCheck[]>("run_diagnosis");
}

export async function listRunningApps(): Promise<RunningApp[]> {
  return invoke<RunningApp[]>("list_running_apps");
}

export async function checkUpdate(): Promise<UpdateInfo> {
  return invoke<UpdateInfo>("check_update");
}

export async function openDownloadPage(): Promise<void> {
  return invoke<void>("open_download_page");
}
