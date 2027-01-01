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
    label: "自动（推荐）",
    description: "Google 和必应谁快用谁，不用填密钥；简繁互转不联网",
  },
  { value: "google", label: "Google 翻译", description: "不用填密钥，查单词时有音标和词义" },
  { value: "bing", label: "必应翻译", description: "不用填密钥，国内网络也能用" },
  { value: "deepl", label: "DeepL", description: "译文自然，要自己申请密钥" },
  { value: "openai", label: "AI 模型（DeepSeek、OpenAI 等）", description: "能指定风格，要自己申请密钥，通常按量收费" },
  { value: "gemini", label: "Google Gemini", description: "AI 模型，要自己申请密钥" },
  { value: "ollama", label: "本地模型", description: "文字不离开这台电脑，要先下载模型" },
  { value: "opencc", label: "只转换简繁", description: "不联网，不能翻译外文" },
];

const STYLE_OPTIONS: { value: TranslationStyle; label: string }[] = [
  { value: "natural", label: "自然（推荐）" },
  { value: "academic", label: "学术" },
  { value: "business", label: "商务" },
  { value: "technical", label: "技术文档" },
  { value: "taiwan_idiomatic", label: "台湾用语" },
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
        osLabel: "",
        gpuName: "NVIDIA GeForce RTX 4060",
        gpuVramGb: 8,
        wingetAvailable: true,
        ollamaInstalled: true,
        ollamaRunning: true,
        ollamaEndpoint: config.engines.ollama.endpoint,
        models: ["gemma4:e4b"],
        configPath: "",
        scriptPath: "",
        resources: [],
      });
      setLoadingEnv(false);
      return;
    }

    try {
      const info = await getResourceEnv();
      setResEnv(info);
    } catch (e) {
      onToast(`没有检测成功：${String(e)}`, "danger");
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
        onToast("这里只是预览，请在软件里测试", "accent");
      }, 300);
      return;
    }
    try {
      const res = await testEngineConnection(engineId);
      onToast(
        res.ok ? `${res.message}（${(res.latencyMs / 1000).toFixed(1)} 秒）` : res.message,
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
      onToast("这里只是预览，请在软件里安装", "accent");
      return;
    }
    setInstallingId(resourceId);
    setInstallLogs([`准备下载与安装 ${resourceId}...`]);
    try {
      await installResource(resourceId);
      onToast("已安装", "success");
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
      onToast("已复制，粘贴给 AI 助手就能代你安装", "success");
    } catch (e) {
      onToast(`复制提示词失败：${String(e)}`, "danger");
    }
  };

  // Ollama lists "name:latest" for a model that is set as "name"
  const wanted = config.engines.ollama.model;
  const localModel =
    resEnv?.models.find((m) => m === wanted || m === `${wanted}:latest`) ?? "";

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
          <SettingRow title="用哪个翻译">
            <PortalSelect<EngineId>
              className="w-[320px]!"
              value={config.engines.primaryEngine}
              onChange={(primaryEngine) => patchEngines({ primaryEngine })}
              options={ENGINE_OPTIONS}
            />
          </SettingRow>
          {config.engines.primaryEngine === "google" && (
            <SettingToggleRow
              title="Google 连不上时改用必应"
              checked={config.engines.enableFailover}
              onChange={(enableFailover) => patchEngines({ enableFailover })}
            />
          )}
          <SettingToggleRow
            title="同时显示两种译文"
            description="只在悬浮卡和试译里生效，原地翻译只用上面那个"
            checked={config.engines.compareMode}
            onChange={(compareMode) => patchEngines({ compareMode })}
          />
          {config.engines.compareMode && (
            <SettingRow title="第二个用哪个">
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
              { value: "online", label: "DeepL / 必应密钥" },
              { value: "openai", label: "AI 模型" },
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
                  <span className="type-section-title">本地模型</span>
                  {resEnv && (
                    <Tag>
                      {resEnv.gpuName}
                      {resEnv.gpuVramGb > 0 ? ` · ${resEnv.gpuVramGb} GB 显存` : ""}
                    </Tag>
                  )}
                  <Tag tone={resEnv?.ollamaRunning ? "success" : "neutral"}>
                    {resEnv?.ollamaRunning
                      ? "Ollama 运行中"
                      : resEnv?.ollamaInstalled
                      ? "Ollama 没有启动"
                      : "没有安装 Ollama"}
                  </Tag>
                </div>
                <p className="type-caption">
                  翻译时文字不离开这台电脑。可以直接点「安装」，也可以勾选后复制提示词，让 AI 助手帮你装。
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
                  复制给 AI 助手的说明
                </Button>
              </div>
            </div>

            {/* Ollama Local Endpoint Config */}
            <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
              <div className="space-y-2">
                <label className="type-label block">Ollama 地址</label>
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
                <label className="type-label block">使用的模型</label>
                {resEnv && resEnv.models.length > 0 ? (
                  <PortalSelect
                    value={localModel}
                    placeholder="选择已安装的模型"
                    onChange={(model) =>
                      patchEngines({ ollama: { ...config.engines.ollama, model } })
                    }
                    options={resEnv.models.map((name) => ({ value: name, label: name }))}
                  />
                ) : (
                  <input
                    type="text"
                    value={config.engines.ollama.model}
                    onChange={(e) =>
                      patchEngines({ ollama: { ...config.engines.ollama, model: e.target.value } })
                    }
                    placeholder="hy-mt1.5-1.8b"
                    className="crystal-input font-mono"
                  />
                )}
              </div>
              <div className="space-y-2">
                <label className="type-label block">翻译风格</label>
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
                          aria-label={`勾选 ${item.name}`}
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
                              <Tag>适合这台电脑</Tag>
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
                              onToast("以后用这个本地模型翻译", "success");
                            }}
                          >
                            用它翻译
                          </Button>
                        )}
                        <Button
                          size="xs"
                          variant={item.installed ? "ghost" : "secondary"}
                          disabled={Boolean(installingId)}
                          icon={<Download size={12} />}
                          onClick={() => void handleInstallResource(item.id)}
                        >
                          {busy ? "安装中…" : item.installed ? "重新下载" : "安装"}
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
                <span className="type-section-title">DeepL</span>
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
                <label className="type-label block">地址（官方或自己搭建的 DeepLX）</label>
                <input
                  type="text"
                  value={config.engines.deeplEndpoint}
                  onChange={(e) => patchEngines({ deeplEndpoint: e.target.value })}
                  className="crystal-input font-mono"
                />
              </div>
              <div className="space-y-1.5">
                <label className="type-label block">密钥（自己搭建的可以不填）</label>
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
                <span className="type-section-title">必应（Azure）</span>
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
                <label className="type-label block">密钥（不填就用免费的）</label>
                <input
                  type="password"
                  value={config.engines.bingAzureKey}
                  onChange={(e) => patchEngines({ bingAzureKey: e.target.value })}
                  placeholder="可选"
                  className="crystal-input font-mono"
                />
              </div>
              <div className="space-y-1.5">
                <label className="type-label block">区域，例如 global 或 eastasia</label>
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
              <span className="type-section-title">AI 模型（DeepSeek、OpenAI、通义、OpenRouter 等）</span>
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
                <label className="type-label block">地址</label>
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
              <label className="type-label block">密钥（只存在这台电脑上，翻译时发给上面的地址）</label>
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
              <label className="type-label block">自己写翻译要求（可以不填）</label>
              <textarea
                rows={2}
                value={config.engines.openai.customPrompt}
                onChange={(e) =>
                  patchEngines({
                    openai: { ...config.engines.openai, customPrompt: e.target.value },
                  })
                }
                placeholder="例如：语气亲切一些，人名不翻译"
                className="crystal-input resize-none"
              />
            </div>
          </div>
        )}

        {providerTab === "gemini" && (
          <div className="space-y-3.5">
            <div className="flex items-center justify-between">
              <span className="type-section-title">Google Gemini</span>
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
                <label className="type-label block">密钥</label>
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
