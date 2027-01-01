import React, { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Check,
  Copy,
  Maximize2,
  Pin,
  PinOff,
  Replace,
  Star,
  Undo2,
  Volume2,
  X,
} from "lucide-react";
import {
  AppConfig,
  EngineResult,
  PopupPayload,
  TargetLang,
  TranslationResponse,
} from "../../lib/types";
import { ALL_TARGETS, DEFAULT_APP_CONFIG } from "../../lib/defaults";
import { previewResponse } from "../../lib/preview";
import { speak } from "../../lib/speech";
import { useAppearance } from "../../lib/appearance";
import {
  copyToClipboard,
  getConfig,
  hidePopupWindow,
  isTauriRuntime,
  onConfigUpdated,
  onPopupTrigger,
  onReplaceUndone,
  pageReady,
  onStreamChunk,
  openMainWithText,
  replaceSelectionWithText,
  resizePopupWindow,
  setPopupPinned,
  toggleFavorite,
  translateText,
  undoLastReplace,
} from "../../lib/tauriApi";
import { Button } from "../ui/Button";
import { Tag } from "../ui/Tag";
import { WaitingLight } from "../ui/WaitingLight";

type QuickTarget = "auto" | TargetLang;
type ReplaceStage = "idle" | "replaced" | "undone";

export const PopupApp: React.FC = () => {
  const [config, setConfig] = useState<AppConfig>(DEFAULT_APP_CONFIG);
  const [sourceText, setSourceText] = useState("");
  const [detectedLabel, setDetectedLabel] = useState("识别中");
  const [targetMode, setTargetMode] = useState<QuickTarget>("auto");
  const [sourceApp, setSourceApp] = useState<string>("");
  const [loading, setLoading] = useState(false);
  const [response, setResponse] = useState<TranslationResponse | null>(null);
  const [streamMap, setStreamMap] = useState<Record<string, string>>({});
  const [pinned, setPinned] = useState(false);
  const [copiedIdx, setCopiedIdx] = useState<number | null>(null);
  const [favorited, setFavorited] = useState(false);
  const [replaceStage, setReplaceStage] = useState<ReplaceStage>("idle");
  const [statusNote, setStatusNote] = useState<string>("");
  const cardRef = useRef<HTMLDivElement>(null);
  const latestRequest = useRef(0);

  useAppearance(config.appearance);

  const flashNote = useCallback((msg: string) => {
    setStatusNote(msg);
    window.setTimeout(() => {
      setStatusNote((prev) => (prev === msg ? "" : prev));
    }, 2200);
  }, []);

  const performReplace = useCallback(
    async (orig: string, translated: string) => {
      if (!translated.trim()) return;
      if (isTauriRuntime()) {
        try {
          await replaceSelectionWithText(orig, translated);
          setReplaceStage("replaced");
        } catch (e) {
          flashNote(String(e));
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
          flashNote("已撤回");
        }
      } catch (e) {
        flashNote(String(e));
      }
    } else {
      setReplaceStage("undone");
      flashNote("预览模式：已撤回并恢复原句");
    }
  }, [replaceStage, flashNote]);

  const executeTranslate = useCallback(
    async (text: string, mode: QuickTarget, appName?: string) => {
      const clean = text.trim();
      if (!clean) return;
      const request = ++latestRequest.current;
      setLoading(true);
      setResponse(null); // or the buttons would still use the previous translation
      setStreamMap({});
      setFavorited(false);
      setReplaceStage("idle");

      if (!isTauriRuntime()) {
        setResponse(previewResponse(clean));
        setDetectedLabel("简体中文");
        setLoading(false);
        return;
      }

      try {
        const res = await translateText({
          text: clean,
          targetOverride: mode === "auto" ? null : mode,
          sourceApp: appName || sourceApp,
          recordHistory: true,
          requestId: String(request),
        });
        if (request !== latestRequest.current) return;
        setResponse(res);
        setDetectedLabel(res.detectedLabel);
      } catch (e) {
        if (request !== latestRequest.current) return;
        setResponse({
          requestId: "err",
          sourceText: clean,
          detectedLang: "other",
          detectedLabel: "检测失败",
          timestamp: Date.now(),
          results: [
            {
              engineId: "error",
              engineLabel: "出错了",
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
        if (request === latestRequest.current) setLoading(false);
      }
    },
    [sourceApp]
  );

  // Listen for Rust config, trigger, stream, and right-click undo events
  useEffect(() => {
    if (!isTauriRuntime()) {
      setSourceText("按住快捷键并选取文字，即刻看到译文。");
      void executeTranslate("按住快捷键并选取文字，即刻看到译文。", "auto", "");
      return;
    }

    void getConfig().then(setConfig).catch(() => {});

    const u1 = onConfigUpdated(setConfig);
    const showText = (payload: PopupPayload) => {
      setSourceText(payload.sourceText);
      setDetectedLabel(payload.detectedLabel);
      setSourceApp(payload.sourceApp || "");
      const mode = (payload.targetMode || "auto") as QuickTarget;
      setTargetMode(mode);
      setCopiedIdx(null);
      setPinned(payload.pinned);
      void executeTranslate(payload.sourceText, mode, payload.sourceApp || "");
    };
    const u2 = onPopupTrigger(showText);
    void u2
      .then(() => pageReady<PopupPayload>())
      .then((payload) => payload && showText(payload))
      .catch(() => {});
    const u3 = onStreamChunk((chunk) => {
      if (chunk.requestId !== String(latestRequest.current)) return;
      const key = `${chunk.engineId}::${chunk.targetLang}`;
      setStreamMap((prev) => ({ ...prev, [key]: chunk.fullText }));
    });
    const u4 = onReplaceUndone((ev) => {
      setReplaceStage("undone");
      flashNote(ev.via === "button" ? "已撤回" : "原文已恢复");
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
    void executeTranslate(sourceText, next, sourceApp);
  };

  const handleClosePopup = useCallback(async () => {
    setPinned(false);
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

  // The languages chosen in the settings, when they are not among the usual three
  const chosen = [
    config.routing.simplifiedTarget,
    config.trigger.secondaryHoldKey === "none" ? null : config.trigger.secondaryTarget,
  ];
  const extraTargets = ALL_TARGETS.filter(
    (t) => chosen.includes(t.value) && !["en", "zh-TW", "zh-Hans"].includes(t.value)
  ).map((t) => ({ id: t.value, label: t.label.slice(0, 1) }));
  if (chosen.includes("both")) extraTargets.push({ id: "both", label: "双" });

  // Right-click anywhere on the popup card triggers 1-click undo when replaced
  const handleCardContextMenu = (e: React.MouseEvent) => {
    if (replaceStage === "replaced") {
      e.preventDefault();
      void performUndo();
    }
  };

  return (
    <div className="w-full h-full p-2 bg-transparent" onContextMenu={handleCardContextMenu}>
      <div className="relative">
        <div
          ref={cardRef}
          className="relative overflow-hidden flex flex-col animate-card-in"
          style={{
            borderRadius: "var(--r-card)",
            background: "var(--card-solid)",
            border: "1px solid var(--line)",
            boxShadow: "var(--shadow-popover)",
          }}
        >
          {/* Draggable Compact Top Bar (drag region isolated strictly to empty spacer so buttons NEVER misfire) */}
          <div
            className="relative z-10 flex items-center justify-between gap-1.5 px-3.5 py-2.5 select-none"
            style={{ borderBottom: "1px solid var(--line-subtle)" }}
          >
            <div className="flex items-center gap-1.5 shrink-0 whitespace-nowrap">
              <Tag>{detectedLabel}</Tag>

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
                    ...extraTargets,
                  ] as { id: QuickTarget; label: string }[]
                ).map((pill) => {
                  const active = targetMode === pill.id;
                  return (
                    <button
                      key={pill.id}
                      type="button"
                      onClick={() => handleQuickTarget(pill.id)}
                      className="px-1 min-w-[22px] py-0.5 text-[12px] font-medium cursor-pointer transition-all"
                      style={{
                        borderRadius: "calc(var(--r-pill) - 2px)",
                        background: active ? "var(--thumb)" : "transparent",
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
              className="flex-1 self-stretch min-w-[8px] cursor-grab active:cursor-grabbing"
            />

            <div className="flex items-center gap-0.5 shrink-0">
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
                title={pinned ? "取消钉住" : "钉住"}
                aria-label={pinned ? "取消钉住" : "钉住"}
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
                aria-label="关闭"
              >
                <X size={13} />
              </button>
            </div>
          </div>

          {/* Active Replace / Right-Click Undo Strip */}
          {(replaceStage === "replaced" || statusNote) && (
            <div
              className="relative z-10 px-3.5 py-2 flex items-center justify-between gap-2 text-[12px]"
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
                  className="inline-flex items-center gap-1 px-2 py-0.5 text-[12px] font-semibold cursor-pointer shrink-0 transition-opacity hover:opacity-85"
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
                  <div className="text-[12px]" style={{ color: "var(--accent-text)" }}>
                    正在输出…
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
                      <Tag>{item.targetLabel}</Tag>
                      <span className="text-[12px] truncate" style={{ color: "var(--text3)" }}>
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
                          onClick={() => speak(item.translatedText, item.targetLang)}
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
                        <div className="text-[12px] mt-1 font-mono" style={{ color: "var(--text3)" }}>
                          / {item.phonetic} /
                        </div>
                      )}
                      {item.dictEntries && item.dictEntries.length > 0 && (
                        <div className="mt-1.5 space-y-0.5">
                          {item.dictEntries.map((d) => (
                            <div key={d.pos} className="text-[12px] flex gap-1.5">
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
              <div className="py-4 text-center type-caption">等待划词…</div>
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
                  speak(primaryResult.translatedText, primaryResult.targetLang)
                }
                className="w-7 h-7 flex items-center justify-center cursor-pointer transition-colors hover:bg-[var(--accent-soft)] disabled:opacity-40"
                style={{ borderRadius: "var(--r-pill)", color: "var(--text2)" }}
                title="朗读"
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
                title="在窗口里打开"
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
        <WaitingLight active={loading} radius="var(--r-card)" appearance={config.appearance} />
      </div>
    </div>
  );
};
