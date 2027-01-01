import React, { useEffect, useRef, useState } from "react";
import {
  ArrowRight,
  Copy,
  Eraser,
  ExternalLink,
  Volume2,
} from "lucide-react";
import {
  AppearanceConfig,
  EngineResult,
  StatsSummary,
  TargetLang,
  TranslationResponse,
} from "../lib/types";
import {
  copyToClipboard,
  isTauriRuntime,
  onStreamChunk,
  showDemoPopup,
  translateText,
} from "../lib/tauriApi";
import { Button } from "../components/ui/Button";
import { Tag } from "../components/ui/Tag";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { WaitingLight } from "../components/ui/WaitingLight";

interface WorkspacePageProps {
  appearance: AppearanceConfig;
  stats: StatsSummary | null;
  prefillText: string;
  onConsumePrefill: () => void;
  onToast: (message: string, tone?: "accent" | "success" | "warning" | "danger") => void;
  onRefreshStats: () => void;
}

const SAMPLE_SNIPPETS = [
  { label: "简体 → 英文/繁体", text: "按住快捷键并选取文字，自动识别语言并快速呈现流畅译文。" },
  { label: "繁体 → 简体", text: "使用滑鼠選取螢幕上的繁體中文軟體說明，瞬間轉換成大陸常用簡體詞彙。" },
  { label: "English → 中文", text: "Translucent liquid glass surfaces refract ambient light without harsh borders." },
  { label: "惯用词测试", text: "这台电脑的内存和鼠标驱动已经在最新版软件里完成优化。" },
];

type PlaygroundTarget = "auto" | TargetLang;

export const WorkspacePage: React.FC<WorkspacePageProps> = ({
  appearance,
  stats,
  prefillText,
  onConsumePrefill,
  onToast,
  onRefreshStats,
}) => {
  const [inputText, setInputText] = useState("");
  const [targetMode, setTargetMode] = useState<PlaygroundTarget>("auto");
  const [loading, setLoading] = useState(false);
  const [response, setResponse] = useState<TranslationResponse | null>(null);
  const [streamMap, setStreamMap] = useState<Record<string, string>>({});
  const latestRequest = useRef(0);

  useEffect(() => {
    if (prefillText.trim()) {
      setInputText(prefillText);
      onConsumePrefill();
      void runTranslate(prefillText, targetMode);
    }
  }, [prefillText]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let active = true;
    const unlistenPromise = onStreamChunk((chunk) => {
      if (!active) return;
      const key = `${chunk.engineId}::${chunk.targetLang}`;
      setStreamMap((prev) => ({ ...prev, [key]: chunk.fullText }));
    });
    return () => {
      active = false;
      unlistenPromise.then((u) => u()).catch(() => {});
    };
  }, []);

  const runTranslate = async (textOverride?: string, modeOverride?: PlaygroundTarget) => {
    const src = (textOverride ?? inputText).trim();
    const mode = modeOverride ?? targetMode;
    if (!src) {
      onToast("请先输入或点选示例文本", "warning");
      return;
    }
    const request = ++latestRequest.current;
    setLoading(true);
    setStreamMap({});

    if (!isTauriRuntime()) {
      setTimeout(() => {
        if (request !== latestRequest.current) return;
        setResponse({
          requestId: "preview",
          sourceText: src,
          detectedLang: "zh-Hans",
          detectedLabel: "简体中文",
          timestamp: Date.now(),
          results: [
            {
              engineId: "google",
              engineLabel: "Google 极速翻译（预览模式）",
              targetLang: "en",
              targetLabel: "英文",
              translatedText:
                "Hold the hotkey and highlight any text to automatically detect the language and display a smooth translation.",
              latencyMs: 148,
              fromCache: false,
            },
            {
              engineId: "opencc",
              engineLabel: "OpenCC 离线 · 台湾正体",
              targetLang: "zh-TW",
              targetLabel: "繁体中文 (台湾)",
              translatedText:
                "按住快捷鍵並選取文字，自動識別語言並快速呈現流暢譯文。",
              latencyMs: 1,
              fromCache: false,
            },
          ],
        });
        setLoading(false);
      }, 240);
      return;
    }

    try {
      const res = await translateText({
        text: src,
        targetOverride: mode === "auto" ? null : mode,
        sourceApp: "试译",
        recordHistory: true,
      });
      onRefreshStats();
      if (request === latestRequest.current) setResponse(res);
    } catch (e) {
      if (request === latestRequest.current) onToast(`翻译失败：${String(e)}`, "danger");
    } finally {
      if (request === latestRequest.current) setLoading(false);
    }
  };

  const handleCopy = async (text: string) => {
    try {
      if (isTauriRuntime()) {
        await copyToClipboard(text);
      } else {
        await navigator.clipboard.writeText(text);
      }
      onToast("已复制译文到剪贴板", "success");
    } catch {
      onToast("复制失败", "danger");
    }
  };

  const handleSpeak = (text: string, lang: string) => {
    if (typeof window === "undefined" || !("speechSynthesis" in window)) return;
    window.speechSynthesis.cancel();
    const u = new SpeechSynthesisUtterance(text);
    u.lang = lang.startsWith("en") ? "en-US" : lang === "zh-TW" ? "zh-TW" : "zh-CN";
    window.speechSynthesis.speak(u);
  };

  const handleDemoPopup = async () => {
    const sample =
      inputText.trim() ||
      "按住快捷键并选取文字，即可自动翻译为英文或繁体中文。";
    if (!isTauriRuntime()) {
      onToast("桌面端运行后将在鼠标位置弹出真实悬浮译卡", "accent");
      return;
    }
    try {
      await showDemoPopup(sample);
    } catch (e) {
      onToast(`演示弹窗启动失败：${String(e)}`, "danger");
    }
  };

  const statItems = [
    { label: "今日翻译", value: stats?.todayCount ?? 0 },
    { label: "累计翻译", value: stats?.totalCount ?? 0 },
    { label: "收藏", value: stats?.favoriteCount ?? 0 },
    { label: "术语", value: stats?.glossaryCount ?? 0 },
  ];

  return (
    <div className="space-y-6 pb-6">
      <div className="flex items-start justify-between gap-4">
        <div>
          <h1 className="type-page-title">试译</h1>
          <p className="type-body mt-1">在这里打字翻译，不影响其他软件</p>
        </div>
        <Button variant="ghost" size="sm" icon={<ExternalLink size={14} />} onClick={handleDemoPopup}>
          试看悬浮卡
        </Button>
      </div>

      <section className="crystal-surface p-5 space-y-4">
        <div className="flex justify-end">
          <SegmentedControl<PlaygroundTarget>
            size="xs"
            value={targetMode}
            onChange={(next) => {
              setTargetMode(next);
              if (inputText.trim()) {
                void runTranslate(inputText, next);
              }
            }}
            options={[
              { value: "auto", label: "自动" },
              { value: "en", label: "译为英文" },
              { value: "zh-TW", label: "转为繁体" },
              { value: "zh-Hans", label: "转为简体" },
              { value: "both", label: "英文 + 繁体" },
            ]}
          />
        </div>

        {/* Input & Output Split */}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          {/* Input Pane */}
          <div className="flex flex-col gap-2.5">
            <textarea
              value={inputText}
              onChange={(e) => setInputText(e.target.value)}
              onKeyDown={(e) => {
                if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
                  e.preventDefault();
                  void runTranslate();
                }
              }}
              rows={6}
              placeholder="输入中文或英文，按 Ctrl+Enter 翻译"
              className="crystal-input crystal-scroll selectable-text resize-none leading-relaxed"
              style={{ minHeight: 192, padding: 16, fontSize: 15 }}
            />
            <div className="flex items-center justify-between">
              <span className="type-caption">
                {response
                  ? `识别为${response.detectedLabel}`
                  : "自动识别简体、繁体和英文"}
              </span>
              <div className="flex items-center gap-2">
                {inputText && (
                  <Button
                    size="sm"
                    variant="ghost"
                    icon={<Eraser size={13} />}
                    onClick={() => {
                      setInputText("");
                      setResponse(null);
                    }}
                  >
                    清空
                  </Button>
                )}
                <Button
                  size="sm"
                  variant="primary"
                  icon={<ArrowRight size={13} />}
                  disabled={loading}
                  onClick={() => void runTranslate()}
                >
                  {loading ? "翻译中…" : "翻译"}
                </Button>
              </div>
            </div>
          </div>

          {/* Output Pane */}
          <div
            className="relative p-4 flex flex-col justify-between gap-3"
            style={{
              minHeight: 192,
              borderRadius: "var(--r-input)",
              background: "color-mix(in srgb, var(--text) 3%, transparent)",
            }}
          >
            <WaitingLight active={loading} radius="var(--r-input)" appearance={appearance} />
            {loading && Object.keys(streamMap).length > 0 ? (
              <div className="space-y-2.5">
                {Object.entries(streamMap).map(([key, txt]) => (
                  <div key={key} className="space-y-1">
                    <span className="type-caption">正在输出…</span>
                    <p className="selectable-text text-[16px] leading-relaxed whitespace-pre-wrap" style={{ color: "var(--text)" }}>
                      {txt}
                    </p>
                  </div>
                ))}
              </div>
            ) : loading ? (
              <div className="space-y-2.5 py-2 animate-shimmer-pulse">
                <div className="h-3.5 w-2/5 rounded-md" style={{ background: "var(--line)" }} />
                <div className="h-4 w-5/6 rounded-md" style={{ background: "var(--line)" }} />
                <div className="h-4 w-3/4 rounded-md" style={{ background: "var(--line)" }} />
              </div>
            ) : response && response.results.length > 0 ? (
              <div className="space-y-4">
                {response.results.map((item: EngineResult, idx: number) => (
                  <div
                    key={`${item.engineId}-${item.targetLang}-${idx}`}
                    className={idx > 0 ? "pt-3.5" : ""}
                    style={idx > 0 ? { borderTop: "1px solid var(--line-subtle)" } : undefined}
                  >
                    <div className="flex items-center justify-between gap-2 mb-1.5">
                      <div className="flex items-center gap-1.5 min-w-0">
                        <Tag>{item.targetLabel}</Tag>
                        <span className="type-caption truncate">
                          {item.engineLabel} · {item.latencyMs}ms
                        </span>
                      </div>
                      {!item.error && (
                        <div className="flex items-center gap-1 shrink-0">
                          <button
                            type="button"
                            onClick={() => handleSpeak(item.translatedText, item.targetLang)}
                            className="w-6 h-6 flex items-center justify-center cursor-pointer hover:bg-[var(--accent-soft)]"
                            style={{ borderRadius: "var(--r-pill)", color: "var(--text2)" }}
                            title="朗读译文"
                            aria-label="朗读译文"
                          >
                            <Volume2 size={13} />
                          </button>
                          <button
                            type="button"
                            onClick={() => void handleCopy(item.translatedText)}
                            className="w-6 h-6 flex items-center justify-center cursor-pointer hover:bg-[var(--accent-soft)]"
                            style={{ borderRadius: "var(--r-pill)", color: "var(--text2)" }}
                            title="复制译文"
                            aria-label="复制译文"
                          >
                            <Copy size={13} />
                          </button>
                        </div>
                      )}
                    </div>

                    {item.error ? (
                      <p className="text-[13px]" style={{ color: "var(--danger)" }}>
                        {item.error}
                      </p>
                    ) : (
                      <>
                        <p
                          className="selectable-text text-[16px] leading-relaxed whitespace-pre-wrap"
                          style={{ color: "var(--text)" }}
                        >
                          {item.translatedText}
                        </p>
                        {item.phonetic && (
                          <div className="text-[12px] mt-1 font-mono" style={{ color: "var(--text3)" }}>
                            / {item.phonetic} /
                          </div>
                        )}
                        {item.dictEntries && item.dictEntries.length > 0 && (
                          <div className="mt-2 space-y-1">
                            {item.dictEntries.map((d) => (
                              <div key={d.pos} className="text-[12px] flex gap-2">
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
                ))}
              </div>
            ) : (
              <p className="type-caption my-auto text-center py-6">译文会显示在这里</p>
            )}
          </div>
        </div>

        {/* Sample quick chips */}
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="type-caption mr-1">
            试试例句
          </span>
          {SAMPLE_SNIPPETS.map((sample) => (
            <button
              key={sample.label}
              type="button"
              onClick={() => {
                setInputText(sample.text);
                void runTranslate(sample.text, targetMode);
              }}
              className="px-2 py-1 text-[13px] cursor-pointer transition-colors text-[var(--text2)] hover:text-[var(--text)] hover:bg-[var(--accent-soft)]"
              style={{ borderRadius: "var(--r-pill)" }}
            >
              {sample.label}
            </button>
          ))}
        </div>
      </section>

      <section className="grid grid-cols-4 gap-3">
        {statItems.map((stat) => (
          <div key={stat.label} className="crystal-surface px-5 py-4">
            <div className="type-caption">{stat.label}</div>
            <div className="type-kpi mt-1">{stat.value}</div>
          </div>
        ))}
      </section>
    </div>
  );
};
