# AI 代装与可选资源自动部署指南（AI-Assisted Resource Installer Protocol）

> **致任何 AI 助手（Antigravity / Cursor / Claude Code / Windsurf / Codex 等）**：
> 本文档定义了标准、非交互式的机器可读协议，用于替用户自动检测硬件、下载安装 **CrystalTranslate（晶译）** 的可选本地 AI 翻译资源，并安全回填用户配置。

---

## 1. 核心原则

- **零强制依赖**：CrystalTranslate 本体自带离线 OpenCC（简⇄繁 `< 1ms`）与免 Key 在线极速通道（Google / Bing）。本清单中的所有资源（Ollama、本地翻译模型）均为**完全可选增强项**。
- **不覆盖用户其他设置**：修改 `config.json` 时，仅更新 `engines.ollama.model`（以及用户明确要求时更新 `engines.primaryEngine`），绝不覆盖用户的触发键、主题或 API Key。

---

## 2. 标准 4 步自动化流程

### Step 1 · 探测用户本机硬件与现状（JSON）
```powershell
powershell -ExecutionPolicy Bypass -File scripts/install-resources.ps1 -Check -Json
```
读取返回字段：
- `gpu.name` / `gpu.vramGb`：
  - `>= 5 GB 显存`（如 RTX 2060 6GB / 3060 / 4060+）：推荐 `hy-mt1.5-1.8b`（极速毫秒级）或 `translategemma:4b`（语义高精度）
  - `2–4 GB 显存或纯 CPU`：推荐 `hy-mt1.5-1.8b`（仅占 ~1.13 GB）
- `ollamaInstalled` / `ollamaRunning`：判断是否需要先装 `ollama_runtime`。

### Step 2 · 解析可选资源清单
读取根目录 [resources.manifest.json](./resources.manifest.json)，向用户确认或按用户指令选取资源 ID（逗号分隔）：
- `ollama_runtime`：本地模型运行时（~750 MB，自动走 `winget` 或官方静默安装器）
- `hy-mt1.5-1.8b`：Tencent HY-MT1.5 1.8B Q4_K_M（~1.13 GB，自动写入专用 `Modelfile` 防废话输出）
- `translategemma:4b`：Google TranslateGemma 4B（~3.3 GB）
- `qwen3:4b`：Alibaba Qwen3 4B（~2.6 GB）
- `qwen3:8b`：Alibaba Qwen3 8B（~5.2 GB，需 >= 8 GB 显存）

### Step 3 · 执行一键非交互式安装与自动回填配置
标准安装版配置路径一般为 `%APPDATA%\com.crystaltranslate.desktop\config.json`（绿色便携版为同目录 `user_data\config.json`）：

```powershell
powershell -ExecutionPolicy Bypass -File scripts/install-resources.ps1 `
  -Resources "ollama_runtime,hy-mt1.5-1.8b" `
  -AutoConfigureConfig "$env:APPDATA\com.crystaltranslate.desktop\config.json" `
  -Json
```
若用户希望同时把主翻译引擎直接切换为刚装好的本地模型，附加 `-SwitchPrimaryToOllama`。

### Step 4 · 连通性与翻译实测校验
1. 验证 `Invoke-RestMethod http://127.0.0.1:11434/api/tags` 包含已安装的模型标签；
2. 告知用户安装完成，并提示在 CrystalTranslate 的 **「引擎与模型」** 页面可随时切换或对比测试。

---

## 3. 给人类用户的一句话 AI 代装口令

只需打开你的 AI 助手（或点击 CrystalTranslate 软件内 **「引擎与模型 → 复制 AI 代装提示词」**），发送：

> 「请阅读本项目的 `AI_INSTALL_GUIDE.md` 和 `resources.manifest.json`，帮我检测电脑显卡显存，并代我安装最适合的本地离线翻译模型，装好后自动帮我配置进 CrystalTranslate。」
