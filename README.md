# CrystalTranslate · 晶译

<p align="center">
  <img src="./public/assets/app-icon.png" width="88" height="88" alt="CrystalTranslate Icon" />
</p>

<p align="center">
  <strong>Windows 11 原生级全局划词翻译插件 · 按住快捷键 + 鼠标选词松手即译</strong><br/>
  Tauri v2 (Rust) + React 19 + Crystal Liquid Glass 液态玻璃美学
</p>

---

## 核心特性

- **丝滑全局划词手势**：默认按住 `Alt` + 鼠标拖拽或双击任意软件中的文字（也可先选中文字再单按一下 `Alt`），松手瞬间在光标旁弹出不抢焦点悬浮译卡（`WS_EX_NOACTIVATE` + `SW_SHOWNOACTIVATE`）。内置 `0x00E8` 哑扫描码注入，彻底告别松开 Alt 误触菜单栏；全面支持自定义 `Ctrl` / `Shift` / `CapsLock（智能长按）` / `鼠标侧键 X1/X2` / `F2` / 副触发直达键，以及「先选词再按热键」并存模式。
- **划词替换原句 + 右键一键撤回**：支持在悬浮译卡点击「替换原句」或直接开启「划词后自动替换原句」，将译文原位写入当前输入框/文档；替换后短时间内**轻点鼠标右键**（或右击悬浮窗 / 点击撤回按钮）即可一键撤回并还原原句，继续打字自动释放右键菜单，零打扰。
- **悬浮窗快捷操作与内嵌设置开关**：悬浮译卡自带 `智能 / 英 / 繁 / 简 / 双` 秒切、替换原句、右键撤回、朗读、收藏、复制、钉住，并内置展开式「快捷设置面板」（无需回主窗口即可一键切换全局总开关、自动替换、右键撤回、默认目标与翻译引擎）。
- **双阶零污染取词引擎**：优先通过 Windows UI Automation (`TextPattern::GetSelection`) 在 `2–8ms` 内直接读取选区，零剪贴板污染；对老旧 Win32 / Canvas 应用自动回退至修饰键中和 + `GetClipboardSequenceNumber()` 序列号轮询 + 自动还原剪贴板。
- **智能双向语言路由（简中 ⇄ 英文 / 繁体中文）**：纯 Rust 微秒级脚本分析 + `zhconv` 差分指纹，精准识别简体中文、繁体中文与英文。简体中文可选译为 **英文 / 繁体中文（台湾正体含惯用词 / 香港繁体 / 通用繁体）/ 英+繁双栏同显**；英文与繁体自动反向转为简体中文；悬浮卡顶部支持 `智能 / 英 / 繁 / 简 / 双` 一键秒切。
- **三层混合翻译引擎（全面可选，开箱即用）**：
  - **Tier 0 · 内嵌离线 OpenCC (`zhconv`)**：简⇄繁 `< 1ms` 纯本地转换，支持两岸三地词汇本地化（如 `鼠标 ⇄ 滑鼠`、`软件 ⇄ 軟體`、`内存 ⇄ 記憶體`）与自定义术语表。
  - **Tier 1 · 零配置在线快译**：内置 Google GTX（含单词音标与词性多义释义）+ Bing 自动容错降级，可选 DeepL / DeepLX 与 Azure 官方 Key，完整支持系统/自定义 HTTP & SOCKS5 代理。
  - **Tier 2 · 前沿 AI 流式精译（云端 + 本地 GPU）**：支持 OpenAI 兼容（DeepSeek / OpenAI / 通义 / SiliconFlow / OpenRouter）、Google Gemini，以及 **本地 Ollama / llama.cpp**（支持 Tencent `HY-MT1.5-1.8B`、Google `TranslateGemma-4B`、Alibaba `Qwen3-4B/8B`），支持 SSE 逐字流式输出与风格定制。
- **可由 AI 代安装可选资源**：提供结构化 [`resources.manifest.json`](./resources.manifest.json)、非交互脚本 [`scripts/install-resources.ps1`](./scripts/install-resources.ps1) 与 [`AI_INSTALL_GUIDE.md`](./AI_INSTALL_GUIDE.md)。既可在软件内点击一键安装，也能一键复制「AI 代装提示词」让任意 AI 助手替你检测显卡、下载模型并自动回填配置。
- **Crystal Liquid Glass 视觉体系**：7 套低饱和主题 + 自定义 HEX「一色拆三用」+ 正交液态玻璃 + 5-Orb 环境光球 + 可折叠侧栏（`Ctrl+B`）+ 外观工作室抽屉 + Canvas 壁纸裁剪调色台。
- **全局启停与绿色便携**：系统托盘 / 主控台 / 全局热键 `Ctrl+Alt+T` 三端联动启停，支持应用黑名单、全屏自动暂停、一键原地替换原文、开机自启与 `portable.flag` 绿色便携模式。

---

## 下载与安装（面向普通用户）

前往本仓库 **Releases** 页面下载对应版本：

1. **标准安装版（推荐）**：下载 `CrystalTranslate_x.x.x_x64-setup.exe`，双击按中文向导完成安装，开箱即用无需配置任何 API Key。
2. **绿色免安装便携版**：下载 `CrystalTranslate_x.x.x_x64-portable.zip`，解压到任意目录运行 `CrystalTranslate.exe`（内置 `portable.flag`，所有配置与历史保存在同目录 `user_data/` 中，可直接拷走分享）。

---

## 可选进阶：让 AI 帮你安装与下载本地离线翻译模型

本软件不强制任何本地大模型；如果你希望在电脑显卡（如 RTX 2060 / 3060 / 4060 等）上离线畅享毫秒级 AI 翻译：

- **方式 A（应用内一键装）**：打开 `引擎与模型 → 本地模型 & AI 代装`，直接点击对应资源的「一键安装」。
- **方式 B（交给 AI 助手全自动代装）**：点击软件内「复制 AI 代装提示词」，或直接对你的 AI 助手（Antigravity / Cursor / Claude Code 等）说：
  > 请阅读 `AI_INSTALL_GUIDE.md` 和 `resources.manifest.json`，帮我检测显卡并自动安装最适合的本地离线翻译模型，装好后配置进 CrystalTranslate。

---

## 开发者本地构建

环境要求：Windows 10/11 (x64)、Node.js 20+、Rust 1.80+、Visual Studio C++ Build Tools、WebView2 Runtime（Windows 11 已自带）。

```powershell
# 1. 安装前端依赖
npm.cmd install

# 2. 启动开发调试（热重载）
npx.cmd tauri dev

# 3. 运行 Rust 单元测试
cd src-tauri && cargo test

# 4. 打包 Windows NSIS 安装包
npx.cmd tauri build
```

---

## 开源协议

本项目基于 [MIT License](./LICENSE) 开源，欢迎 Star、Fork 与分享。
