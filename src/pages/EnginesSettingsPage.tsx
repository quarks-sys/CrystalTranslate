import React, { useEffect, useState } from "react";
import { Copy, Download, RefreshCw, Terminal } from "lucide-react";
import {
  AppConfig,
  EngineId,
  ResourceEnvInfo,
  ResourceLogEvent,
  TranslationStyle,
} from "../lib/types";
import {
  copyToClipboard,
  getAiInstallPrompt,
  getResourceEnv,
  installResource,
  isTauriRuntime,
  onResourceLog,
  testEngineConnection,
} from "../lib/tauriApi";
import { PortalSelect } from "../components/ui/PortalSelect";
import { SettingRow, SettingToggleRow } from "../components/ui/SettingRow";
import { Tag } from "../components/ui/Tag";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { Button } from "../components/ui/Button";

interface EnginesSettingsPageProps {
  config: AppConfig;
  onUpdateConfig: (next: AppConfig) => void;
  onToast: (message: string, tone?: "accent" | "success" | "warning" | "danger") => void;
}

const ENGINE_OPTIONS: { value: EngineId; label: string; description: string }[] = [
  {
    value: "auto_hybrid",
    label: "智能混合引擎（默认推荐 · 免 Key）",
    description: "简繁走本地 OpenCC <1ms，中英走 Google 极速通道并自动容错切换 Bing",
  },
  { value: "google", label: "Google 极速翻译（免 Key）", description: "支持单词音标与词性多义释义" },
  { value: "bing", label: "Bing / Azure 微软翻译", description: "支持免费通道或官方 Azure 200万字/月免费额度" },
  { value: "deepl", label: "DeepL / DeepLX", description: "欧美语系自然度标杆，支持官方 Key 或自建 DeepLX" },
  { value: "openai", label: "OpenAI 兼容大模型（SSE 流式）", description: "支持 DeepSeek / OpenAI / 通义千问 / 硅基流动 / OpenRouter" },
  { value: "gemini", label: "Google Gemini 大模型（SSE 流式）", description: "Gemini 2.5 Flash 极速流式精译" },
  { value: "ollama", label: "本地离线大模型（Ollama / llama.cpp）", description: "完全断网隐私运行 HY-MT1.5 / TranslateGemma / Qwen3" },
  { value: "opencc", label: "纯离线 OpenCC（仅简繁互转）", description: "零联网消耗，专用于简体与台湾/香港繁体高速转换" },
];

const STYLE_OPTIONS: { value: TranslationStyle; label: string }[] = [
  { value: "natural", label: "自然流畅（通用默认）" },
  { value: "academic", label: "学术论文严谨风" },
  { value: "business", label: "商务邮件得体风" },
  { value: "technical", label: "代码与工程技术风" },
  { value: "taiwan_idiomatic", label: "台湾地道惯用表达" },
];

export const EnginesSettingsPage: React.FC<EnginesSettingsPageProps> = ({
  config,
  onUpdateConfig,
  onToast,
}) => {
  const [providerTab, setProviderTab] = useState<"resources" | "online" | "openai" | "gemini">("resources");
  const [testingId, setTestingId] = useState<string | null>(null);
  const [resEnv, setResEnv] = useState<ResourceEnvInfo | null>(null);
  const [loadingEnv, setLoadingEnv] = useState(false);
  const [selectedResources, setSelectedResources] = useState<string[]>([
    "ollama_runtime",
    "hy-mt1.5-1.8b",
  ]);
  const [installingId, setInstallingId] = useState<string | null>(null);
  const [installLogs, setInstallLogs] = useState<string[]>([]);

  const patchEngines = (partial: Partial<AppConfig["engines"]>) => {
    onUpdateConfig({
      ...config,
      engines: { ...config.engines, ...partial },
    });
  };

  const refreshEnv = async () => {
    setLoadingEnv(true);
    if (!isTauriRuntime()) {
      setResEnv({
        osLabel: "Windows 11 Pro (x64)",
        gpuName: "NVIDIA GeForce RTX 2060",
        gpuVramGb: 6.0,
        wingetAvailable: true,
        ollamaInstalled: false,
        ollamaRunning: false,
        ollamaEndpoint: config.engines.ollama.endpoint,
        configPath: "%APPDATA%\\com.crystaltranslate.desktop\\config.json",
        scriptPath: "scripts/install-resources.ps1",
        resources: [
          {
            id: "ollama_runtime",
            category: "runtime",
            name: "Ollama 本地模型运行引擎",
            sizeLabel: "~750 MB",
            vramRequirement: "CPU 或 NVIDIA/AMD GPU",
            description: "用于在本机离线运行 HY-MT1.5 / TranslateGemma / Qwen3 等翻译模型。",
            installed: false,
            requiresOllama: false,
            recommendedForGpu: true,
            cliCommand: "winget install -e --id Ollama.Ollama",
          },
          {
            id: "hy-mt1.5-1.8b",
            category: "model",
            name: "Tencent HY-MT1.5 1.8B (Q4_K_M)",
            sizeLabel: "~1.13 GB",
            vramRequirement: ">= 2 GB 显存",
            description: "腾讯 2026 轻量专业翻译模型，毫秒首字响应，极省资源。",
            installed: false,
            requiresOllama: true,
            recommendedForGpu: true,
            cliCommand: "powershell -ExecutionPolicy Bypass -File scripts/install-resources.ps1 -Resources hy-mt1.5-1.8b",
          },
          {
            id: "translategemma:4b",
            category: "model",
            name: "Google TranslateGemma 4B",
            sizeLabel: "~3.3 GB",
            vramRequirement: ">= 5 GB 显存",
            description: "Google Gemma 3 翻译微调模型，6GB 显存黄金甜点。",
            installed: false,
            requiresOllama: true,
            recommendedForGpu: true,
            cliCommand: "ollama pull translategemma:4b",
          },
          {
            id: "qwen3:4b",
            category: "model",
            name: "Alibaba Qwen3 4B",
            sizeLabel: "~2.6 GB",
            vramRequirement: ">= 4 GB 显存",
            description: "通义千问新一代轻量模型，中文与台湾繁体语感极佳。",
            installed: false,
            requiresOllama: true,
            recommendedForGpu: true,
            cliCommand: "ollama pull qwen3:4b",
          },
        ],
      });
      setLoadingEnv(false);
      return;
    }

    try {
      const info = await getResourceEnv();
      setResEnv(info);
    } catch (e) {
      onToast(`检测本机环境失败：${String(e)}`, "danger");
    } finally {
      setLoadingEnv(false);
    }
  };

  useEffect(() => {
    void refreshEnv();
  }, []);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let active = true;
    const unlisten = onResourceLog((ev: ResourceLogEvent) => {
      if (!active) return;
      setInstallLogs((prev) => [...prev.slice(-80), `[${ev.resourceId}] ${ev.line}`]);
      if (ev.status === "success") {
        setInstallingId(null);
        void refreshEnv();
      } else if (ev.status === "error") {
        setInstallingId(null);
      }
    });
    return () => {
      active = false;
      unlisten.then((u) => u()).catch(() => {});
    };
  }, []);

  const handleTest = async (engineId: string) => {
    setTestingId(engineId);
    if (!isTauriRuntime()) {
      setTimeout(() => {
        setTestingId(null);
        onToast("预览模式：真实连通性检测需在桌面应用中运行", "accent");
      }, 300);
      return;
    }
    try {
      const res = await testEngineConnection(engineId);
      onToast(
        res.ok ? `${res.message} (${res.latencyMs}ms)` : `检测未通过：${res.message}`,
        res.ok ? "success" : "danger"
      );
    } catch (e) {
      onToast(String(e), "danger");
    } finally {
      setTestingId(null);
    }
  };

  const handleInstallResource = async (resourceId: string) => {
    if (!isTauriRuntime()) {
      onToast("桌面端运行后可一键静默安装并实时查看下载进度", "accent");
      return;
    }
    setInstallingId(resourceId);
    setInstallLogs([`准备下载与安装 ${resourceId}...`]);
    try {
      await installResource(resourceId);
      onToast(`资源 ${resourceId} 已安装完成`, "success");
      if (resourceId !== "ollama_runtime") {
        patchEngines({
          ollama: { ...config.engines.ollama, model: resourceId },
        });
      }
      await refreshEnv();
    } catch (e) {
      onToast(String(e), "danger");
    } finally {
      setInstallingId(null);
    }
  };

  const handleCopyAiPrompt = async () => {
    const targets = selectedResources.length > 0 ? selectedResources : ["ollama_runtime", "hy-mt1.5-1.8b"];
    try {
      let prompt = "";
      if (isTauriRuntime()) {
        prompt = await getAiInstallPrompt(targets);
        await copyToClipboard(prompt);
      } else {
        prompt = `请按仓库中的 AI_INSTALL_GUIDE.md 和 resources.manifest.json，帮我自动安装并配置 CrystalTranslate 可选资源：${targets.join(", ")}。运行：powershell -ExecutionPolicy Bypass -File scripts/install-resources.ps1 -Resources "${targets.join(",")}" -Json`;
        await navigator.clipboard.writeText(prompt);
      }
      onToast("已复制「AI 代装提示词」，粘贴给任意 AI 助手即可全自动代装并配置", "success");
    } catch (e) {
      onToast(`复制提示词失败：${String(e)}`, "danger");
    }
  };

  const toggleSelectResource = (id: string) => {
    setSelectedResources((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
    );
  };

  return (
    <div className="space-y-4 pb-6">
      <div className="pb-2">
        <h1 className="type-page-title">引擎与模型</h1>
        <p className="type-body mt-1">默认就能用，不需要填密钥。下面的云端接口和本地模型都是可选的。</p>
      </div>

      {/* Section 1: Orchestration & Proxy */}
      <section className="crystal-surface px-5 pt-4 pb-1">
        <div className="flex items-center justify-between gap-3 pb-2">
          <h2 className="type-section-title">翻译引擎</h2>
          <Button
            size="xs"
            variant="secondary"
            disabled={testingId === config.engines.primaryEngine}
            onClick={() => void handleTest(config.engines.primaryEngine)}
          >
            {testingId === config.engines.primaryEngine ? "测试中…" : "测试连接"}
          </Button>
        </div>

        <div>
          <SettingRow title="主力引擎">
            <PortalSelect<EngineId>
              className="w-[320px]!"
              value={config.engines.primaryEngine}
              onChange={(primaryEngine) => patchEngines({ primaryEngine })}
              options={ENGINE_OPTIONS}
            />
          </SettingRow>
          <SettingToggleRow
            title="主引擎连不上时自动换备用通道"
            description="Google 不可用时改用 Bing"
            checked={config.engines.enableFailover}
            onChange={(enableFailover) => patchEngines({ enableFailover })}
          />
          <SettingToggleRow
            title="两个引擎对照"
            description="悬浮卡里同时显示两份译文"
            checked={config.engines.compareMode}
            onChange={(compareMode) => patchEngines({ compareMode })}
          />
          {config.engines.compareMode && (
            <SettingRow title="对照引擎">
              <PortalSelect<EngineId>
                className="w-[320px]!"
                value={config.engines.secondaryEngine}
                onChange={(secondaryEngine) => patchEngines({ secondaryEngine })}
                options={ENGINE_OPTIONS}
              />
            </SettingRow>
          )}
          <SettingRow title="网络代理">
            <div className="flex items-center gap-2">
              {config.engines.proxyMode === "custom" && (
                <input
                  type="text"
                  aria-label="代理地址"
                  value={config.engines.customProxyUrl}
                  onChange={(e) => patchEngines({ customProxyUrl: e.target.value })}
                  placeholder="http://127.0.0.1:7890"
                  className="crystal-input font-mono"
                  style={{ width: 240 }}
                />
              )}
              <PortalSelect<AppConfig["engines"]["proxyMode"]>
                className="w-[168px]!"
                value={config.engines.proxyMode}
                onChange={(proxyMode) => patchEngines({ proxyMode })}
                options={[
                  { value: "system", label: "跟随系统" },
                  { value: "none", label: "不走代理" },
                  { value: "custom", label: "自定义" },
                ]}
              />
            </div>
          </SettingRow>
        </div>
      </section>

      {/* Section 2: Optional Providers & AI-Assisted Resource Installer */}
      <section className="crystal-surface p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <SegmentedControl<"resources" | "online" | "openai" | "gemini">
            size="xs"
            value={providerTab}
            onChange={setProviderTab}
            options={[
              { value: "resources", label: "本地模型" },
              { value: "online", label: "DeepL / Azure" },
              { value: "openai", label: "OpenAI 兼容" },
              { value: "gemini", label: "Gemini" },
            ]}
          />
        </div>

        {providerTab === "resources" && (
          <div className="space-y-4">
            {/* Hardware & AI-Assisted Delegation Header */}
            <div className="flex flex-wrap items-center justify-between gap-4">
              <div className="space-y-1">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="type-section-title">离线翻译模型</span>
                  {resEnv && (
                    <Tag>
                      {resEnv.gpuName}
                      {resEnv.gpuVramGb > 0 ? ` · ${resEnv.gpuVramGb} GB VRAM` : ""}
                    </Tag>
                  )}
                  <Tag tone={resEnv?.ollamaRunning ? "success" : "neutral"}>
                    {resEnv?.ollamaRunning
                      ? "Ollama 运行中"
                      : resEnv?.ollamaInstalled
                      ? "Ollama 已装（未启动）"
                      : "未安装 Ollama（可选）"}
                  </Tag>
                </div>
                <p className="type-caption">
                  可以直接点「一键安装」，也可以勾选后复制提示词，让 AI 助手帮你装。
                </p>
              </div>

              <div className="flex items-center gap-2">
                <Button
                  size="sm"
                  variant="ghost"
                  icon={<RefreshCw size={14} className={loadingEnv ? "animate-spin" : ""} />}
                  onClick={() => void refreshEnv()}
                >
                  重新检测
                </Button>
                <Button
                  size="sm"
                  variant="secondary"
                  icon={<Copy size={14} />}
                  onClick={() => void handleCopyAiPrompt()}
                >
                  复制 AI 代装提示词
                </Button>
              </div>
            </div>

            {/* Ollama Local Endpoint Config */}
            <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
              <div className="space-y-2">
                <label className="type-label block">Ollama / llama.cpp 地址</label>
                <input
                  type="text"
                  value={config.engines.ollama.endpoint}
                  onChange={(e) =>
                    patchEngines({ ollama: { ...config.engines.ollama, endpoint: e.target.value } })
                  }
                  className="crystal-input font-mono"
                />
              </div>
              <div className="space-y-2">
                <label className="type-label block">当前选用的本地模型名</label>
                <input
                  type="text"
                  value={config.engines.ollama.model}
                  onChange={(e) =>
                    patchEngines({ ollama: { ...config.engines.ollama, model: e.target.value } })
                  }
                  placeholder="hy-mt1.5-1.8b / translategemma:4b"
                  className="crystal-input font-mono"
                />
              </div>
              <div className="space-y-2">
                <label className="type-label block">本地模型翻译风格</label>
                <PortalSelect<TranslationStyle>
                  value={config.engines.ollama.style}
                  onChange={(style) =>
                    patchEngines({ ollama: { ...config.engines.ollama, style } })
                  }
                  options={STYLE_OPTIONS}
                />
              </div>
            </div>

            {/* Resource Cards List */}
            {resEnv && resEnv.resources.length > 0 && (
              <div
                className="overflow-hidden"
                style={{
                  borderRadius: "var(--r-input)",
                  border: "1px solid var(--line)",
                }}
              >
                {resEnv.resources.map((item) => {
                  const checked = selectedResources.includes(item.id);
                  const busy = installingId === item.id;
                  return (
                    <div
                      key={item.id}
                      className="setting-row px-4 py-3 flex flex-wrap items-center justify-between gap-3 transition-colors hover:bg-[color-mix(in_srgb,var(--text)_3%,transparent)]"
                    >
                      <div className="flex items-start gap-3 min-w-0 flex-1">
                        <input
                          type="checkbox"
                          checked={checked}
                          onChange={() => toggleSelectResource(item.id)}
                          className="mt-1 accent-[var(--accent)] cursor-pointer"
                          aria-label={`勾选 ${item.name} 加入 AI 代装列表`}
                        />
                        <div className="min-w-0 space-y-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="text-[13px] font-semibold" style={{ color: "var(--text)" }}>
                              {item.name}
                            </span>
                            <span className="type-caption">
                              {item.sizeLabel} · {item.vramRequirement}
                            </span>
                            {item.recommendedForGpu && !item.installed && (
                              <Tag>适配本机显卡</Tag>
                            )}
                            {item.installed && (
                              <Tag tone="success">已安装</Tag>
                            )}
                          </div>
                          <p className="type-caption">{item.description}</p>
                        </div>
                      </div>

                      <div className="flex items-center gap-2 shrink-0">
                        {item.installed && item.category === "model" && (
                          <Button
                            size="xs"
                            variant="secondary"
                            onClick={() => {
                              patchEngines({
                                primaryEngine: "ollama",
                                ollama: { ...config.engines.ollama, model: item.id },
                              });
                              onToast(`已将主力引擎切换为本地模型 ${item.id}`, "success");
                            }}
                          >
                            设为当前模型
                          </Button>
                        )}
                        <Button
                          size="xs"
                          variant={item.installed ? "ghost" : "secondary"}
                          disabled={Boolean(installingId)}
                          icon={<Download size={12} />}
                          onClick={() => void handleInstallResource(item.id)}
                        >
                          {busy ? "安装中…" : item.installed ? "重新下载" : "一键安装"}
                        </Button>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}

            {/* Live Installer Terminal Log */}
            {installLogs.length > 0 && (
              <div
                className="p-3.5 space-y-1.5"
                style={{
                  borderRadius: "var(--r-input)",
                  background: "color-mix(in srgb, var(--bg-subtle) 85%, transparent)",
                  border: "1px solid var(--line)",
                }}
              >
                <div className="flex items-center justify-between text-[12px]" style={{ color: "var(--text2)" }}>
                  <span className="inline-flex items-center gap-1.5 font-medium">
                    <Terminal size={12} />
                    <span>安装日志</span>
                  </span>
                  <button
                    type="button"
                    onClick={() => setInstallLogs([])}
                    className="cursor-pointer hover:underline"
                    style={{ color: "var(--text3)" }}
                  >
                    清空日志
                  </button>
                </div>
                <pre className="crystal-scroll selectable-text text-[12px] font-mono max-h-36 overflow-y-auto whitespace-pre-wrap leading-relaxed" style={{ color: "var(--text2)" }}>
                  {installLogs.join("\n")}
                </pre>
              </div>
            )}
          </div>
        )}

        {providerTab === "online" && (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
            <div className="space-y-3">
              <div className="flex items-center justify-between">
                <span className="type-section-title">DeepL / DeepLX 配置</span>
                <Button
                  size="xs"
                  variant="secondary"
                  disabled={testingId === "deepl"}
                  onClick={() => void handleTest("deepl")}
                >
                  测试连接
                </Button>
              </div>
              <div className="space-y-1.5">
                <label className="type-label block">API 端点（官方或自建 DeepLX URL）</label>
                <input
                  type="text"
                  value={config.engines.deeplEndpoint}
                  onChange={(e) => patchEngines({ deeplEndpoint: e.target.value })}
                  className="crystal-input font-mono"
                />
              </div>
              <div className="space-y-1.5">
                <label className="type-label block">DeepL API Key（自建免密 DeepLX 可留空）</label>
                <input
                  type="password"
                  value={config.engines.deeplApiKey}
                  onChange={(e) => patchEngines({ deeplApiKey: e.target.value })}
                  placeholder="xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx:fx"
                  className="crystal-input font-mono"
                />
              </div>
            </div>

            <div className="space-y-3">
              <div className="flex items-center justify-between">
                <span className="type-section-title">Bing / Azure Translator 配置</span>
                <Button
                  size="xs"
                  variant="secondary"
                  disabled={testingId === "bing"}
                  onClick={() => void handleTest("bing")}
                >
                  测试连接
                </Button>
              </div>
              <div className="space-y-1.5">
                <label className="type-label block">Azure Translator Key（留空自动走免费 Edge 通道）</label>
                <input
                  type="password"
                  value={config.engines.bingAzureKey}
                  onChange={(e) => patchEngines({ bingAzureKey: e.target.value })}
                  placeholder="可选：填写 Azure F0 免费 200 万字/月 Key"
                  className="crystal-input font-mono"
                />
              </div>
              <div className="space-y-1.5">
                <label className="type-label block">Azure 区域（如 global / eastasia）</label>
                <input
                  type="text"
                  value={config.engines.bingAzureRegion}
                  onChange={(e) => patchEngines({ bingAzureRegion: e.target.value })}
                  className="crystal-input font-mono"
                />
              </div>
            </div>
          </div>
        )}

        {providerTab === "openai" && (
          <div className="space-y-3.5">
            <div className="flex items-center justify-between">
              <span className="type-section-title">OpenAI 兼容接口（DeepSeek / OpenAI / 通义 / OpenRouter）</span>
              <Button
                size="xs"
                variant="secondary"
                disabled={testingId === "openai"}
                onClick={() => void handleTest("openai")}
              >
                测试连接
              </Button>
            </div>
            <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
              <div className="space-y-2">
                <label className="type-label block">Base URL</label>
                <input
                  type="text"
                  value={config.engines.openai.baseUrl}
                  onChange={(e) =>
                    patchEngines({ openai: { ...config.engines.openai, baseUrl: e.target.value } })
                  }
                  placeholder="https://api.deepseek.com/v1"
                  className="crystal-input font-mono"
                />
              </div>
              <div className="space-y-2">
                <label className="type-label block">模型名称</label>
                <input
                  type="text"
                  value={config.engines.openai.model}
                  onChange={(e) =>
                    patchEngines({ openai: { ...config.engines.openai, model: e.target.value } })
                  }
                  placeholder="deepseek-chat / gpt-4o-mini"
                  className="crystal-input font-mono"
                />
              </div>
              <div className="space-y-2">
                <label className="type-label block">翻译风格</label>
                <PortalSelect<TranslationStyle>
                  value={config.engines.openai.style}
                  onChange={(style) =>
                    patchEngines({ openai: { ...config.engines.openai, style } })
                  }
                  options={STYLE_OPTIONS}
                />
              </div>
            </div>
            <div className="space-y-1">
              <label className="type-label block">API Key（仅保存在本机，永不上传任何第三方服务器）</label>
              <input
                type="password"
                value={config.engines.openai.apiKey}
                onChange={(e) =>
                  patchEngines({ openai: { ...config.engines.openai, apiKey: e.target.value } })
                }
                placeholder="sk-..."
                className="crystal-input font-mono"
              />
            </div>
            <div className="space-y-1">
              <label className="type-label block">自定义 System Prompt（留空使用内置专业翻译指令）</label>
              <textarea
                rows={2}
                value={config.engines.openai.customPrompt}
                onChange={(e) =>
                  patchEngines({
                    openai: { ...config.engines.openai, customPrompt: e.target.value },
                  })
                }
                placeholder="可选：自定义翻译语气或格式约束..."
                className="crystal-input resize-none"
              />
            </div>
          </div>
        )}

        {providerTab === "gemini" && (
          <div className="space-y-3.5">
            <div className="flex items-center justify-between">
              <span className="type-section-title">Google Gemini API 配置</span>
              <Button
                size="xs"
                variant="secondary"
                disabled={testingId === "gemini"}
                onClick={() => void handleTest("gemini")}
              >
                测试连接
              </Button>
            </div>
            <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
              <div className="space-y-2">
                <label className="type-label block">Gemini API Key</label>
                <input
                  type="password"
                  value={config.engines.gemini.apiKey}
                  onChange={(e) =>
                    patchEngines({ gemini: { ...config.engines.gemini, apiKey: e.target.value } })
                  }
                  placeholder="AIza..."
                  className="crystal-input font-mono"
                />
              </div>
              <div className="space-y-2">
                <label className="type-label block">模型名称</label>
                <input
                  type="text"
                  value={config.engines.gemini.model}
                  onChange={(e) =>
                    patchEngines({ gemini: { ...config.engines.gemini, model: e.target.value } })
                  }
                  placeholder="gemini-2.5-flash"
                  className="crystal-input font-mono"
                />
              </div>
              <div className="space-y-2">
                <label className="type-label block">翻译风格</label>
                <PortalSelect<TranslationStyle>
                  value={config.engines.gemini.style}
                  onChange={(style) =>
                    patchEngines({ gemini: { ...config.engines.gemini, style } })
                  }
                  options={STYLE_OPTIONS}
                />
              </div>
            </div>
          </div>
        )}
      </section>
    </div>
  );
};
