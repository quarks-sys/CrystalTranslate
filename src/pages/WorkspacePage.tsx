import React, { useEffect, useState } from "react";
import {
  ArrowRight,
  Copy,
  Eraser,
  ExternalLink,
  Languages,
  Power,
  Sparkles,
  Volume2,
} from "lucide-react";
import {
  AppConfig,
  EngineResult,
  StatsSummary,
  TargetLang,
  TranslationResponse,
} from "../lib/types";
import { formatHoldKeyLabel } from "../lib/defaults";
import {
  copyToClipboard,
  isTauriRuntime,
  onStreamChunk,
  showDemoPopup,
  translateText,
} from "../lib/tauriApi";
import { Button } from "../components/ui/Button";
import { Switch } from "../components/ui/Switch";
import { SegmentedControl } from "../components/ui/SegmentedControl";

interface WorkspacePageProps {
  config: AppConfig;
  stats: StatsSummary | null;
  prefillText: string;
  onConsumePrefill: () => void;
  onToggleGlobalEnabled: (enabled: boolean) => void;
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
  config,
  stats,
  prefillText,
  onConsumePrefill,
  onToggleGlobalEnabled,
  onToast,
  onRefreshStats,
}) => {
  const [inputText, setInputText] = useState("");
  const [targetMode, setTargetMode] = useState<PlaygroundTarget>("auto");
  const [loading, setLoading] = useState(false);
  const [response, setResponse] = useState<TranslationResponse | null>(null);
  const [streamMap, setStreamMap] = useState<Record<string, string>>({});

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
    setLoading(true);
    setStreamMap({});

    if (!isTauriRuntime()) {
      setTimeout(() => {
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
        sourceApp: "实时工作台",
        recordHistory: true,
      });
      setResponse(res);
      onRefreshStats();
    } catch (e) {
      onToast(`翻译失败：${String(e)}`, "danger");
    } finally {
      setLoading(false);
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

  const holdKeyLabel = formatHoldKeyLabel(config.trigger.holdKey);
  const bannerCustom = config.appearance.customBanner;

  return (
    <div className="space-y-5 pb-6">
      {/* Crystal UI Spec 3.1 · 34%/66% Golden Hero Art Banner with Dynamic Feather Mask */}
      <section className="crystal-surface relative overflow-hidden min-h-[168px] flex items-center">
        {/* Right 64% Panoramic Illustration Stage */}
        <div className="absolute inset-0 pointer-events-none">
          {bannerCustom ? (
            <div
              className="banner-feather-mask absolute inset-0 bg-center bg-cover"
              style={{
                backgroundImage: `url(${bannerCustom.dataUrl})`,
                opacity: bannerCustom.opacity,
                filter: `blur(${bannerCustom.blur}px) brightness(${bannerCustom.brightness}) saturate(${bannerCustom.saturation})`,
                transform: `translate(${bannerCustom.offsetX}%, ${bannerCustom.offsetY}%) scale(${bannerCustom.scale}) scaleX(${
                  bannerCustom.flipX ? -1 : 1
                })`,
              }}
            />
          ) : (
            <div
              className="banner-feather-mask absolute inset-0 bg-right bg-cover"
              style={{
                backgroundImage: "url('/assets/banner-ink.jpg')",
                opacity: config.appearance.darkMode ? 0.36 : 0.92,
                filter: config.appearance.darkMode
                  ? "brightness(0.75) contrast(1.08) saturate(0.85)"
                  : "none",
              }}
            />
          )}
        </div>

        {/* Left 38% Negative Space Content Layer */}
        <div className="relative z-10 w-full px-6 py-5 flex flex-wrap items-center justify-between gap-4">
          <div className="max-w-[520px] space-y-2">
            <div className="inline-flex items-center gap-2">
              <span
                className="inline-flex items-center gap-1.5 px-2.5 py-0.5 text-[11.5px] font-medium"
                style={{
                  borderRadius: "var(--r-pill)",
                  background: "var(--accent-soft)",
                  color: "var(--accent-text)",
                }}
              >
                <Sparkles size={12} />
                <span>全局划词实时工作台</span>
              </span>
              <span
                className="text-[11.5px] font-medium px-2 py-0.5"
                style={{
                  borderRadius: "var(--r-pill)",
                  background: "color-mix(in srgb, var(--card-solid) 72%, transparent)",
                  color: "var(--text2)",
                  border: "1px solid var(--line-subtle)",
                }}
              >
                按住 {holdKeyLabel} + 鼠标选词即译
              </span>
            </div>

            <h1 className="type-page-title">晶译 · 轻盈无感的全局划词翻译</h1>
            <p className="type-body max-w-[460px]">
              支持简体中文与英文、繁体中文智能双向互译，离线 OpenCC 毫秒转换与在线 / 本地大模型按需组合。
            </p>
          </div>

          {/* Right Controls: Master Enable Toggle + Single Demo CTA */}
          <div
            className="flex items-center gap-3 px-4 py-3"
            style={{
              borderRadius: "calc(var(--r-card) - 2px)",
              background: "color-mix(in srgb, var(--card-solid) 76%, transparent)",
              border: "1px solid var(--line)",
              backdropFilter: "blur(14px)",
            }}
          >
            <div className="flex items-center gap-2.5 pr-3" style={{ borderRight: "1px solid var(--line)" }}>
              <div
                className="w-8 h-8 rounded-xl flex items-center justify-center"
                style={{
                  background: config.trigger.enabled
                    ? "var(--success-soft)"
                    : "color-mix(in srgb, var(--text3) 14%, transparent)",
                  color: config.trigger.enabled ? "var(--success)" : "var(--text3)",
                }}
              >
                <Power size={15} />
              </div>
              <div>
                <div className="text-[12.5px] font-semibold" style={{ color: "var(--text)" }}>
                  全局划词开关
                </div>
                <div className="text-[11px]" style={{ color: "var(--text3)" }}>
                  {config.trigger.globalToggleHotkey} 快速启停
                </div>
              </div>
              <Switch
                checked={config.trigger.enabled}
                onChange={onToggleGlobalEnabled}
                ariaLabel="全局划词开关"
              />
            </div>

            <Button
              variant="secondary"
              size="sm"
              icon={<ExternalLink size={13} />}
              onClick={handleDemoPopup}
            >
              试看悬浮译卡
            </Button>
          </div>
        </div>
      </section>

      {/* Compact 4-Metric KPI Strip */}
      <section className="grid grid-cols-4 gap-3.5">
        {[
          {
            label: "今日翻译",
            value: stats?.todayCount ?? 0,
            hint: "划词与工作台实时统计",
          },
          {
            label: "累计历史",
            value: stats?.totalCount ?? 0,
            hint: "本机 SQLite 隐私保存",
          },
          {
            label: "收藏词句",
            value: stats?.favoriteCount ?? 0,
            hint: "一键回顾高频表达",
          },
          {
            label: "术语与缓存",
            value: (stats?.glossaryCount ?? 0) + (stats?.cacheEntries ?? 0),
            hint: `${stats?.glossaryCount ?? 0} 术语 · ${stats?.cacheEntries ?? 0} 缓存`,
          },
        ].map((kpi) => (
          <div key={kpi.label} className="crystal-surface px-4 py-3.5">
            <div className="type-caption">{kpi.label}</div>
            <div className="type-kpi mt-1">{kpi.value}</div>
            <div className="text-[11px] mt-1 truncate" style={{ color: "var(--text3)" }}>
              {kpi.hint}
            </div>
          </div>
        ))}
      </section>

      {/* Interactive Live Translation Studio */}
      <section className="crystal-surface p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            <Languages size={15} style={{ color: "var(--accent-text)" }} />
            <h2 className="type-section-title">实时双向试译板</h2>
          </div>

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
              { value: "auto", label: "智能双向" },
              { value: "en", label: "译为英文" },
              { value: "zh-TW", label: "转为繁体" },
              { value: "zh-Hans", label: "转为简体" },
              { value: "both", label: "英 + 繁双栏" },
            ]}
          />
        </div>

        {/* Sample quick chips */}
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="text-[11.5px] mr-1" style={{ color: "var(--text3)" }}>
            快速填入示例：
          </span>
          {SAMPLE_SNIPPETS.map((sample) => (
            <button
              key={sample.label}
              type="button"
              onClick={() => {
                setInputText(sample.text);
                void runTranslate(sample.text, targetMode);
              }}
              className="px-2.5 py-1 text-[11.5px] font-medium cursor-pointer transition-colors hover:opacity-90"
              style={{
                borderRadius: "var(--r-pill)",
                background: "color-mix(in srgb, var(--card-solid) 65%, transparent)",
                border: "1px solid var(--line)",
                color: "var(--text2)",
              }}
            >
              {sample.label}
            </button>
          ))}
        </div>

        {/* Input & Output Split */}
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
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
              placeholder="输入任意简体中文、繁体中文或英文，按 Ctrl+Enter 立即翻译..."
              className="crystal-input crystal-scroll selectable-text resize-none leading-relaxed"
              style={{ minHeight: 156 }}
            />
            <div className="flex items-center justify-between">
              <span className="type-caption">
                {response
                  ? `已识别源语言：${response.detectedLabel}`
                  : "支持中简 / 中繁 / 英文微秒级自动识别"}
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
                  {loading ? "翻译中..." : "立即翻译"}
                </Button>
              </div>
            </div>
          </div>

          {/* Output Pane */}
          <div
            className="p-4 flex flex-col justify-between gap-3"
            style={{
              minHeight: 156,
              borderRadius: "var(--r-input)",
              background: "color-mix(in srgb, var(--card-solid) 52%, transparent)",
              border: "1px solid var(--line)",
            }}
          >
            {loading && Object.keys(streamMap).length > 0 ? (
              <div className="space-y-2.5">
                {Object.entries(streamMap).map(([key, txt]) => (
                  <div key={key} className="space-y-1">
                    <span className="type-caption">AI 流式输出中...</span>
                    <p className="selectable-text text-[14px] leading-relaxed whitespace-pre-wrap" style={{ color: "var(--text)" }}>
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
                        <span
                          className="text-[11px] font-medium px-2 py-0.5 shrink-0"
                          style={{
                            borderRadius: "var(--r-pill)",
                            background: "var(--accent-soft)",
                            color: "var(--accent-text)",
                          }}
                        >
                          {item.targetLabel}
                        </span>
                        <span className="text-[11.5px] truncate" style={{ color: "var(--text3)" }}>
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
                          >
                            <Volume2 size={13} />
                          </button>
                          <button
                            type="button"
                            onClick={() => void handleCopy(item.translatedText)}
                            className="w-6 h-6 flex items-center justify-center cursor-pointer hover:bg-[var(--accent-soft)]"
                            style={{ borderRadius: "var(--r-pill)", color: "var(--text2)" }}
                            title="复制译文"
                          >
                            <Copy size={13} />
                          </button>
                        </div>
                      )}
                    </div>

                    {item.error ? (
                      <p className="text-[12.5px]" style={{ color: "var(--danger)" }}>
                        {item.error}
                      </p>
                    ) : (
                      <>
                        <p
                          className="selectable-text text-[14px] leading-relaxed whitespace-pre-wrap"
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
              <div className="my-auto text-center py-6 space-y-1">
                <p className="text-[13px] font-medium" style={{ color: "var(--text2)" }}>
                  准备就绪，等待翻译
                </p>
                <p className="type-caption">
                  或者在任意浏览器、文档、聊天软件中按住 {holdKeyLabel} 并拖选文字即可触发
                </p>
              </div>
            )}
          </div>
        </div>
      </section>
    </div>
  );
};
