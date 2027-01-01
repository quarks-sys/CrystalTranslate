import React, { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Check,
  Copy,
  Maximize2,
  Pin,
  PinOff,
  Replace,
  Settings2,
  Star,
  Undo2,
  Volume2,
  X,
} from "lucide-react";
import {
  AppConfig,
  EngineId,
  EngineResult,
  PopupPayload,
  SimplifiedTargetMode,
  TargetLang,
  TranslationResponse,
} from "../../lib/types";
import { DEFAULT_APP_CONFIG } from "../../lib/defaults";
import { applyAppearanceToDocument } from "../../lib/themes";
import {
  copyToClipboard,
  getConfig,
  hidePopupWindow,
  isTauriRuntime,
  onConfigUpdated,
  onPopupTrigger,
  onReplaceUndone,
  onStreamChunk,
  openMainWithText,
  replaceSelectionWithText,
  resizePopupWindow,
  saveConfig,
  setGlobalEnabled,
  setPopupPinned,
  toggleFavorite,
  translateText,
  undoLastReplace,
} from "../../lib/tauriApi";
import { Button } from "../ui/Button";
import { Switch } from "../ui/Switch";

type QuickTarget = "auto" | TargetLang;
type ReplaceStage = "idle" | "replaced" | "undone";

export const PopupApp: React.FC = () => {
  const [config, setConfig] = useState<AppConfig>(DEFAULT_APP_CONFIG);
  const configRef = useRef<AppConfig>(DEFAULT_APP_CONFIG);
  const [sourceText, setSourceText] = useState("");
  const [detectedLabel, setDetectedLabel] = useState("识别中");
  const [targetMode, setTargetMode] = useState<QuickTarget>("auto");
  const [sourceApp, setSourceApp] = useState<string>("");
  const [loading, setLoading] = useState(false);
  const [response, setResponse] = useState<TranslationResponse | null>(null);
  const [streamMap, setStreamMap] = useState<Record<string, string>>({});
  const [pinned, setPinned] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [copiedIdx, setCopiedIdx] = useState<number | null>(null);
  const [favorited, setFavorited] = useState(false);
  const [replaceStage, setReplaceStage] = useState<ReplaceStage>("idle");
  const [statusNote, setStatusNote] = useState<string>("");
  const cardRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    configRef.current = config;
    applyAppearanceToDocument(config.appearance);
  }, [config]);

  const flashNote = useCallback((msg: string) => {
    setStatusNote(msg);
    window.setTimeout(() => {
      setStatusNote((prev) => (prev === msg ? "" : prev));
    }, 2200);
  }, []);

  const persistConfig = useCallback((next: AppConfig) => {
    setConfig(next);
    configRef.current = next;
    if (isTauriRuntime()) {
      void saveConfig(next).catch(() => {});
    }
  }, []);

  const performReplace = useCallback(
    async (orig: string, translated: string) => {
      if (!translated.trim()) return;
      if (isTauriRuntime()) {
        try {
          await replaceSelectionWithText(orig, translated);
          setReplaceStage("replaced");
        } catch (e) {
          flashNote(`替换失败：${String(e)}`);
        }
      } else {
        setReplaceStage("replaced");
        flashNote("预览模式：已模拟替换原句");
      }
    },
    [flashNote]
  );

  const performUndo = useCallback(async () => {
    if (replaceStage !== "replaced") return;
    if (isTauriRuntime()) {
      try {
        const ok = await undoLastReplace();
        if (ok) {
          setReplaceStage("undone");
          flashNote("已一键撤回并恢复原句");
        }
      } catch (e) {
        flashNote(`撤回失败：${String(e)}`);
      }
    } else {
      setReplaceStage("undone");
      flashNote("预览模式：已撤回并恢复原句");
    }
  }, [replaceStage, flashNote]);

  const executeTranslate = useCallback(
    async (text: string, mode: QuickTarget, appName?: string, allowAutoReplace = false) => {
      const clean = text.trim();
      if (!clean) return;
      setLoading(true);
      setStreamMap({});
      setFavorited(false);
      setReplaceStage("idle");

      if (!isTauriRuntime()) {
        const demoRes: TranslationResponse = {
          requestId: "demo",
          sourceText: clean,
          detectedLang: "zh-Hans",
          detectedLabel: "简体中文",
          historyId: "demo-id",
          timestamp: Date.now(),
          results: [
            {
              engineId: "google",
              engineLabel: "Google 极速翻译",
              targetLang: "en",
              targetLabel: "英文",
              translatedText:
                "Hold the shortcut key and highlight text to translate instantly with Crystal Liquid Glass.",
              latencyMs: 120,
              fromCache: false,
            },
            {
              engineId: "opencc",
              engineLabel: "OpenCC 离线 · 台湾正体",
              targetLang: "zh-TW",
              targetLabel: "繁体中文 (台湾)",
              translatedText: "按住快捷鍵並選取文字，即刻享受絲滑液態玻璃劃詞翻譯。",
              latencyMs: 1,
              fromCache: false,
            },
          ],
        };
        setResponse(demoRes);
        setDetectedLabel("简体中文");
        setLoading(false);
        if (allowAutoReplace && configRef.current.trigger.autoReplaceSelection) {
          void performReplace(clean, demoRes.results[0].translatedText);
        }
        return;
      }

      try {
        const res = await translateText({
          text: clean,
          targetOverride: mode === "auto" ? null : mode,
          sourceApp: appName || sourceApp || "全局划词",
          recordHistory: true,
        });
        setResponse(res);
        setDetectedLabel(res.detectedLabel);

        const firstOk = res.results.find((r) => !r.error && r.translatedText.trim());
        if (allowAutoReplace && configRef.current.trigger.autoReplaceSelection && firstOk) {
          await performReplace(clean, firstOk.translatedText);
        }
      } catch (e) {
        setResponse({
          requestId: "err",
          sourceText: clean,
          detectedLang: "other",
          detectedLabel: "检测失败",
          timestamp: Date.now(),
          results: [
            {
              engineId: "error",
              engineLabel: "错误提示",
              targetLang: "auto",
              targetLabel: "提示",
              translatedText: "",
              latencyMs: 0,
              fromCache: false,
              error: String(e),
            },
          ],
        });
      } finally {
        setLoading(false);
      }
    },
    [sourceApp, performReplace]
  );

  // Listen for Rust config, trigger, stream, and right-click undo events
  useEffect(() => {
    if (!isTauriRuntime()) {
      setSourceText("按住快捷键并选取文字，即刻享受丝滑液态玻璃划词翻译。");
      void executeTranslate("按住快捷键并选取文字，即刻享受丝滑液态玻璃划词翻译。", "auto", "", false);
      return;
    }

    void getConfig().then(setConfig).catch(() => {});

    const u1 = onConfigUpdated(setConfig);
    const u2 = onPopupTrigger((payload: PopupPayload) => {
      setSourceText(payload.sourceText);
      setDetectedLabel(payload.detectedLabel);
      setSourceApp(payload.sourceApp || "");
      const mode = (payload.targetMode || "auto") as QuickTarget;
      setTargetMode(mode);
      setCopiedIdx(null);
      setSettingsOpen(false);
      void executeTranslate(payload.sourceText, mode, payload.sourceApp || "", true);
    });
    const u3 = onStreamChunk((chunk) => {
      const key = `${chunk.engineId}::${chunk.targetLang}`;
      setStreamMap((prev) => ({ ...prev, [key]: chunk.fullText }));
    });
    const u4 = onReplaceUndone((ev) => {
      setReplaceStage("undone");
      flashNote(ev.via === "right_click" ? "已通过右键一键撤回原句" : "已撤回并恢复原句");
    });

    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        void hidePopupWindow();
      }
    };
    window.addEventListener("keydown", onKey);

    return () => {
      window.removeEventListener("keydown", onKey);
      u1.then((u) => u()).catch(() => {});
      u2.then((u) => u()).catch(() => {});
      u3.then((u) => u()).catch(() => {});
      u4.then((u) => u()).catch(() => {});
    };
  }, [executeTranslate, flashNote]);

  // Dynamically measure rendered height and resize popup cleanly
  useEffect(() => {
    if (!isTauriRuntime() || !cardRef.current) return;
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        const h = Math.ceil(entry.contentRect.height) + 18;
        const w = config.general.popupWidth || 400;
        void resizePopupWindow(w, Math.max(150, Math.min(540, h)));
      }
    });
    ro.observe(cardRef.current);
    return () => ro.disconnect();
  }, [config.general.popupWidth]);

  const primaryResult: EngineResult | undefined = response?.results.find(
    (r) => !r.error && r.translatedText
  );

  const handleCopy = async (text: string, idx = 0) => {
    if (!text) return;
    if (isTauriRuntime()) await copyToClipboard(text);
    else await navigator.clipboard.writeText(text);
    setCopiedIdx(idx);
    window.setTimeout(() => setCopiedIdx(null), 1600);
  };

  const handleSpeak = (text: string, lang: string) => {
    if (typeof window === "undefined" || !("speechSynthesis" in window)) return;
    window.speechSynthesis.cancel();
    const u = new SpeechSynthesisUtterance(text);
    u.lang = lang.startsWith("en") ? "en-US" : lang === "zh-TW" ? "zh-TW" : "zh-CN";
    window.speechSynthesis.speak(u);
  };

  const handleFavorite = async () => {
    if (!isTauriRuntime()) {
      setFavorited((v) => !v);
      return;
    }
    if (!response?.historyId) return;
    try {
      const next = await toggleFavorite(response.historyId);
      setFavorited(next);
      flashNote(next ? "已收藏该词句" : "已取消收藏");
    } catch {
      // ignore
    }
  };

  const handleTogglePin = async () => {
    const next = !pinned;
    setPinned(next);
    if (isTauriRuntime()) {
      await setPopupPinned(next);
    }
  };

  const handleQuickTarget = (next: QuickTarget) => {
    setTargetMode(next);
    void executeTranslate(sourceText, next, sourceApp, false);
  };

  const handleClosePopup = useCallback(async () => {
    setPinned(false);
    setSettingsOpen(false);
    if (!isTauriRuntime()) return;
    try {
      await hidePopupWindow();
    } catch {
      try {
        await getCurrentWindow().hide();
      } catch {
        // ignore
      }
    }
  }, []);

  // Right-click anywhere on the popup card triggers 1-click undo when replaced
  const handleCardContextMenu = (e: React.MouseEvent) => {
    if (replaceStage === "replaced") {
      e.preventDefault();
      void performUndo();
    }
  };

  return (
    <div className="w-full h-full p-2 bg-transparent" onContextMenu={handleCardContextMenu}>
      <div
        ref={cardRef}
        className="relative overflow-hidden flex flex-col animate-card-in"
        style={{
          borderRadius: "var(--r-card)",
          background: config.appearance.glassEnabled
            ? `rgba(var(--card-rgb), ${Math.max(0.82, config.appearance.glassOpacity + 0.48).toFixed(2)})`
            : "var(--card-solid)",
          border: "1px solid var(--line)",
          boxShadow: "var(--shadow-popover), var(--glass-inset)",
          backdropFilter: config.appearance.glassEnabled
            ? `blur(${Math.max(22, config.appearance.glassBlur)}px) saturate(190%)`
            : "none",
        }}
      >
        {/* Subtle Ambient Glow Strip Inside Popup */}
        <div
          aria-hidden="true"
          className="absolute -top-10 -right-10 w-36 h-36 rounded-full blur-3xl pointer-events-none opacity-65"
          style={{ background: "var(--orb-1)" }}
        />

        {/* Draggable Compact Top Bar (drag region isolated strictly to empty spacer so buttons NEVER misfire) */}
        <div
          className="relative z-10 flex items-center justify-between gap-1.5 px-3.5 py-2.5 select-none"
          style={{ borderBottom: "1px solid var(--line-subtle)" }}
        >
          <div className="flex items-center gap-1.5 shrink-0">
            <img
              src="/assets/app-icon.png"
              alt="CrystalTranslate"
              className="w-4 h-4 rounded-[4px] shrink-0"
            />
            <span
              className="text-[11px] font-medium px-1.5 py-0.5 shrink-0 whitespace-nowrap"
              style={{
                borderRadius: "var(--r-pill)",
                background: "var(--accent-soft)",
                color: "var(--accent-text)",
              }}
            >
              {detectedLabel}
            </span>

            {/* Instant Target Switch Pills */}
            <div
              className="flex items-center p-0.5 gap-0.5"
              style={{
                borderRadius: "var(--r-pill)",
                background: "color-mix(in srgb, var(--text) 5.5%, transparent)",
              }}
            >
              {(
                [
                  { id: "auto", label: "智能" },
                  { id: "en", label: "英" },
                  { id: "zh-TW", label: "繁" },
                  { id: "zh-Hans", label: "简" },
                  { id: "both", label: "双" },
                ] as { id: QuickTarget; label: string }[]
              ).map((pill) => {
                const active = targetMode === pill.id;
                return (
                  <button
                    key={pill.id}
                    type="button"
                    onClick={() => handleQuickTarget(pill.id)}
                    className="px-2 py-0.5 text-[11px] font-medium cursor-pointer transition-all"
                    style={{
                      borderRadius: "calc(var(--r-pill) - 2px)",
                      background: active ? "var(--card-solid)" : "transparent",
                      color: active ? "var(--accent-text)" : "var(--text2)",
                      boxShadow: active ? "0 1px 3px rgba(0,0,0,0.08)" : "none",
                    }}
                  >
                    {pill.label}
                  </button>
                );
              })}
            </div>
          </div>

          {/* Dedicated Drag Spacer */}
          <div
            data-tauri-drag-region
            className="flex-1 self-stretch min-w-[16px] cursor-grab active:cursor-grabbing"
          />

          {/* Quick Settings + Pin + Close Controls */}
          <div className="flex items-center gap-0.5 shrink-0">
            <button
              type="button"
              onPointerDown={(e) => e.stopPropagation()}
              onClick={() => setSettingsOpen((v) => !v)}
              className="w-6 h-6 flex items-center justify-center cursor-pointer transition-colors hover:bg-[var(--accent-soft)]"
              style={{
                borderRadius: "var(--r-pill)",
                color: settingsOpen ? "var(--accent-text)" : "var(--text3)",
                background: settingsOpen ? "var(--accent-soft)" : "transparent",
              }}
              title="悬浮窗快捷设置开关"
              aria-label="悬浮窗快捷设置"
            >
              <Settings2 size={12.5} />
            </button>
            <button
              type="button"
              onPointerDown={(e) => e.stopPropagation()}
              onClick={() => void handleTogglePin()}
              className="w-6 h-6 flex items-center justify-center cursor-pointer transition-colors hover:bg-[var(--accent-soft)]"
              style={{
                borderRadius: "var(--r-pill)",
                color: pinned ? "var(--accent-text)" : "var(--text3)",
                background: pinned ? "var(--accent-soft)" : "transparent",
              }}
              title={pinned ? "取消钉住" : "钉住译卡"}
              aria-label={pinned ? "取消钉住" : "钉住译卡"}
            >
              {pinned ? <Pin size={12.5} /> : <PinOff size={12.5} />}
            </button>
            <button
              type="button"
              onPointerDown={(e) => e.stopPropagation()}
              onClick={() => void handleClosePopup()}
              className="w-6 h-6 flex items-center justify-center cursor-pointer transition-colors hover:bg-[var(--danger-soft)] hover:text-[var(--danger)]"
              style={{ borderRadius: "var(--r-pill)", color: "var(--text3)" }}
              title="关闭 (Esc)"
              aria-label="关闭译卡"
            >
              <X size={13} />
            </button>
          </div>
        </div>

        {/* Inline Popup Quick Settings Drawer */}
        {settingsOpen && (
          <div
            className="relative z-10 px-3.5 py-2.5 space-y-2 animate-card-in"
            style={{
              background: "color-mix(in srgb, var(--bg-subtle) 78%, transparent)",
              borderBottom: "1px solid var(--line)",
            }}
          >
            <div className="flex items-center justify-between text-[12px]">
              <span className="font-medium" style={{ color: "var(--text)" }}>
                全局划词监听开关
              </span>
              <Switch
                size="sm"
                checked={config.trigger.enabled}
                onChange={(enabled) => {
                  const next = { ...config, trigger: { ...config.trigger, enabled } };
                  setConfig(next);
                  if (isTauriRuntime()) void setGlobalEnabled(enabled);
                }}
                ariaLabel="全局划词监听开关"
              />
            </div>

            <div className="flex items-center justify-between text-[12px]">
              <span style={{ color: "var(--text2)" }}>划词翻译后自动替换原句</span>
              <Switch
                size="sm"
                checked={config.trigger.autoReplaceSelection}
                onChange={(autoReplaceSelection) =>
                  persistConfig({
                    ...config,
                    trigger: { ...config.trigger, autoReplaceSelection },
                  })
                }
                ariaLabel="划词翻译后自动替换原句"
              />
            </div>

            <div className="flex items-center justify-between text-[12px]">
              <span style={{ color: "var(--text2)" }}>替换后右键一键撤回原句</span>
              <Switch
                size="sm"
                checked={config.trigger.rightClickUndoReplace}
                onChange={(rightClickUndoReplace) =>
                  persistConfig({
                    ...config,
                    trigger: { ...config.trigger, rightClickUndoReplace },
                  })
                }
                ariaLabel="替换后右键一键撤回原句"
              />
            </div>

            <div className="flex items-center justify-between text-[12px]">
              <span style={{ color: "var(--text2)" }}>显示原文预览 / 外部点击自动收起</span>
              <div className="flex items-center gap-2">
                <Switch
                  size="sm"
                  checked={config.general.popupShowSource}
                  onChange={(popupShowSource) =>
                    persistConfig({
                      ...config,
                      general: { ...config.general, popupShowSource },
                    })
                  }
                  ariaLabel="显示原文预览"
                />
                <Switch
                  size="sm"
                  checked={config.general.popupAutoHideOnBlur}
                  onChange={(popupAutoHideOnBlur) =>
                    persistConfig({
                      ...config,
                      general: { ...config.general, popupAutoHideOnBlur },
                    })
                  }
                  ariaLabel="外部点击自动收起"
                />
              </div>
            </div>

            {/* Quick Default Target & Engine Switch */}
            <div
              className="pt-2 flex flex-wrap items-center justify-between gap-2"
              style={{ borderTop: "1px solid var(--line-subtle)" }}
            >
              <div className="flex items-center gap-1">
                <span className="text-[11px]" style={{ color: "var(--text3)" }}>
                  简中默认:
                </span>
                {(
                  [
                    { id: "en", label: "英文" },
                    { id: "zh-Hant", label: "繁体" },
                    { id: "both", label: "双栏" },
                  ] as { id: SimplifiedTargetMode; label: string }[]
                ).map((m) => (
                  <button
                    key={m.id}
                    type="button"
                    onClick={() =>
                      persistConfig({
                        ...config,
                        routing: { ...config.routing, simplifiedTarget: m.id },
                      })
                    }
                    className="px-1.5 py-0.5 text-[11px] font-medium cursor-pointer"
                    style={{
                      borderRadius: "6px",
                      background:
                        config.routing.simplifiedTarget === m.id
                          ? "var(--accent-soft)"
                          : "transparent",
                      color:
                        config.routing.simplifiedTarget === m.id
                          ? "var(--accent-text)"
                          : "var(--text2)",
                    }}
                  >
                    {m.label}
                  </button>
                ))}
              </div>

              <div className="flex items-center gap-1">
                <span className="text-[11px]" style={{ color: "var(--text3)" }}>
                  引擎:
                </span>
                {(
                  [
                    { id: "auto_hybrid", label: "混合" },
                    { id: "google", label: "Google" },
                    { id: "bing", label: "Bing" },
                    { id: "ollama", label: "本地AI" },
                  ] as { id: EngineId; label: string }[]
                ).map((eng) => (
                  <button
                    key={eng.id}
                    type="button"
                    onClick={() => {
                      persistConfig({
                        ...config,
                        engines: { ...config.engines, primaryEngine: eng.id },
                      });
                      void executeTranslate(sourceText, targetMode, sourceApp, false);
                    }}
                    className="px-1.5 py-0.5 text-[11px] font-medium cursor-pointer"
                    style={{
                      borderRadius: "6px",
                      background:
                        config.engines.primaryEngine === eng.id
                          ? "var(--accent-soft)"
                          : "transparent",
                      color:
                        config.engines.primaryEngine === eng.id
                          ? "var(--accent-text)"
                          : "var(--text2)",
                    }}
                  >
                    {eng.label}
                  </button>
                ))}
              </div>
            </div>
          </div>
        )}

        {/* Active Replace / Right-Click Undo Strip */}
        {(replaceStage === "replaced" || statusNote) && (
          <div
            className="relative z-10 px-3.5 py-2 flex items-center justify-between gap-2 text-[11.5px]"
            style={{
              background:
                replaceStage === "replaced" ? "var(--lavender-soft)" : "var(--success-soft)",
              color: replaceStage === "replaced" ? "var(--lavender)" : "var(--success)",
              borderBottom: "1px solid var(--line-subtle)",
            }}
          >
            <span className="font-medium truncate">
              {replaceStage === "replaced"
                ? config.trigger.undoHotkey
                  ? `已替换原句 · 按 ${config.trigger.undoHotkey} 撤回`
                  : config.trigger.rightClickUndoReplace
                    ? "已替换原句 · 点击鼠标右键即可撤回"
                    : "已替换原句 · 右击本卡或点击右侧按钮撤回"
                : statusNote}
            </span>
            {replaceStage === "replaced" && (
              <button
                type="button"
                onClick={() => void performUndo()}
                className="inline-flex items-center gap-1 px-2 py-0.5 text-[11px] font-semibold cursor-pointer shrink-0 transition-opacity hover:opacity-85"
                style={{
                  borderRadius: "var(--r-pill)",
                  background: "var(--card-solid)",
                  color: "var(--lavender)",
                  border: "1px solid var(--line)",
                }}
              >
                <Undo2 size={11} />
                <span>撤回原句</span>
              </button>
            )}
          </div>
        )}

        {/* Optional Source Text Preview */}
        {config.general.popupShowSource && sourceText && (
          <div
            className="relative z-10 px-3.5 py-2 text-[12px] leading-snug line-clamp-2 selectable-text"
            style={{
              color: "var(--text3)",
              background: "color-mix(in srgb, var(--text) 2.6%, transparent)",
              borderBottom: "1px solid var(--line-subtle)",
            }}
          >
            {sourceText}
          </div>
        )}

        {/* Translation Results Area */}
        <div className="crystal-scroll relative z-10 px-3.5 py-3 max-h-[300px] overflow-y-auto space-y-3">
          {loading && Object.keys(streamMap).length > 0 ? (
            Object.entries(streamMap).map(([key, txt]) => (
              <div key={key} className="space-y-1">
                <div className="text-[11px]" style={{ color: "var(--accent-text)" }}>
                  流式输出中...
                </div>
                <p
                  className="selectable-text leading-relaxed whitespace-pre-wrap"
                  style={{
                    color: "var(--text)",
                    fontSize: `${config.general.popupFontSize}px`,
                  }}
                >
                  {txt}
                </p>
              </div>
            ))
          ) : loading ? (
            <div className="space-y-2 py-1 animate-shimmer-pulse">
              <div className="h-3.5 w-1/3 rounded" style={{ background: "var(--line)" }} />
              <div className="h-4 w-11/12 rounded" style={{ background: "var(--line)" }} />
              <div className="h-4 w-4/5 rounded" style={{ background: "var(--line)" }} />
            </div>
          ) : response && response.results.length > 0 ? (
            response.results.map((item, idx) => (
              <div
                key={`${item.engineId}-${item.targetLang}-${idx}`}
                className={idx > 0 ? "pt-2.5" : ""}
                style={idx > 0 ? { borderTop: "1px solid var(--line-subtle)" } : undefined}
              >
                <div className="flex items-center justify-between gap-2 mb-1">
                  <div className="flex items-center gap-1.5 min-w-0">
                    <span
                      className="text-[10.5px] font-medium px-1.5 py-0.5 shrink-0"
                      style={{
                        borderRadius: "var(--r-pill)",
                        background: "var(--accent-soft)",
                        color: "var(--accent-text)",
                      }}
                    >
                      {item.targetLabel}
                    </span>
                    <span className="text-[11px] truncate" style={{ color: "var(--text3)" }}>
                      {item.engineLabel} · {item.latencyMs}ms
                    </span>
                  </div>

                  {!item.error && item.translatedText && (
                    <div className="flex items-center gap-0.5 shrink-0">
                      <button
                        type="button"
                        onClick={() => void performReplace(sourceText, item.translatedText)}
                        className="w-6 h-6 flex items-center justify-center cursor-pointer hover:bg-[var(--accent-soft)]"
                        style={{ borderRadius: "var(--r-pill)", color: "var(--text3)" }}
                        title="用此条替换原句"
                      >
                        <Replace size={12} />
                      </button>
                      <button
                        type="button"
                        onClick={() => handleSpeak(item.translatedText, item.targetLang)}
                        className="w-6 h-6 flex items-center justify-center cursor-pointer hover:bg-[var(--accent-soft)]"
                        style={{ borderRadius: "var(--r-pill)", color: "var(--text3)" }}
                        title="朗读"
                      >
                        <Volume2 size={12} />
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleCopy(item.translatedText, idx)}
                        className="w-6 h-6 flex items-center justify-center cursor-pointer hover:bg-[var(--accent-soft)]"
                        style={{
                          borderRadius: "var(--r-pill)",
                          color: copiedIdx === idx ? "var(--success)" : "var(--text3)",
                        }}
                        title="复制此条"
                      >
                        {copiedIdx === idx ? <Check size={12} /> : <Copy size={12} />}
                      </button>
                    </div>
                  )}
                </div>

                {item.error ? (
                  <p className="text-[12px]" style={{ color: "var(--danger)" }}>
                    {item.error}
                  </p>
                ) : (
                  <>
                    <p
                      className="selectable-text leading-relaxed whitespace-pre-wrap"
                      style={{
                        color: "var(--text)",
                        fontSize: `${config.general.popupFontSize}px`,
                      }}
                    >
                      {item.translatedText}
                    </p>
                    {item.phonetic && (
                      <div className="text-[11.5px] mt-1 font-mono" style={{ color: "var(--text3)" }}>
                        / {item.phonetic} /
                      </div>
                    )}
                    {item.dictEntries && item.dictEntries.length > 0 && (
                      <div className="mt-1.5 space-y-0.5">
                        {item.dictEntries.map((d) => (
                          <div key={d.pos} className="text-[11.5px] flex gap-1.5">
                            <span
                              className="font-medium shrink-0"
                              style={{ color: "var(--accent-text)" }}
                            >
                              {d.pos}
                            </span>
                            <span style={{ color: "var(--text2)" }}>{d.terms.join("；")}</span>
                          </div>
                        ))}
                      </div>
                    )}
                  </>
                )}
              </div>
            ))
          ) : (
            <div className="py-4 text-center type-caption">等待划词触发...</div>
          )}
        </div>

        {/* Bottom Essential Action Bar (Replace / Right-Click Undo + Speak + Favorite + Open Main + Copy) */}
        <div
          className="relative z-10 flex items-center justify-between gap-2 px-3.5 py-2.5"
          style={{ borderTop: "1px solid var(--line-subtle)" }}
        >
          <div className="flex items-center gap-1">
            {replaceStage === "replaced" ? (
              <Button
                size="xs"
                variant="lavender"
                icon={<Undo2 size={12.5} />}
                onClick={() => void performUndo()}
              >
                撤回原句{config.trigger.undoHotkey && ` (${config.trigger.undoHotkey})`}
              </Button>
            ) : (
              <Button
                size="xs"
                variant="secondary"
                disabled={!primaryResult}
                icon={<Replace size={12.5} />}
                onClick={() =>
                  primaryResult && void performReplace(sourceText, primaryResult.translatedText)
                }
              >
                替换原句
              </Button>
            )}

            <button
              type="button"
              disabled={!primaryResult}
              onClick={() =>
                primaryResult &&
                handleSpeak(primaryResult.translatedText, primaryResult.targetLang)
              }
              className="w-7 h-7 flex items-center justify-center cursor-pointer transition-colors hover:bg-[var(--accent-soft)] disabled:opacity-40"
              style={{ borderRadius: "var(--r-pill)", color: "var(--text2)" }}
              title="朗读主译文"
            >
              <Volume2 size={13} />
            </button>

            <button
              type="button"
              disabled={!response?.historyId}
              onClick={() => void handleFavorite()}
              className="w-7 h-7 flex items-center justify-center cursor-pointer transition-colors hover:bg-[var(--accent-soft)] disabled:opacity-40"
              style={{
                borderRadius: "var(--r-pill)",
                color: favorited ? "var(--warning)" : "var(--text2)",
              }}
              title={favorited ? "取消收藏" : "收藏此译文"}
            >
              <Star size={13} fill={favorited ? "currentColor" : "none"} />
            </button>

            <button
              type="button"
              disabled={!sourceText}
              onClick={() => {
                if (isTauriRuntime()) void openMainWithText(sourceText);
              }}
              className="w-7 h-7 flex items-center justify-center cursor-pointer transition-colors hover:bg-[var(--accent-soft)] disabled:opacity-40"
              style={{ borderRadius: "var(--r-pill)", color: "var(--text2)" }}
              title="在主控台展开"
            >
              <Maximize2 size={12.5} />
            </button>
          </div>

          <Button
            size="xs"
            variant="primary"
            disabled={!primaryResult}
            icon={copiedIdx === 0 ? <Check size={12.5} /> : <Copy size={12.5} />}
            onClick={() => primaryResult && void handleCopy(primaryResult.translatedText, 0)}
          >
            {copiedIdx === 0 ? "已复制" : "复制译文"}
          </Button>
        </div>
      </div>
    </div>
  );
};
