# CrystalTranslate · 晶译

<p align="center">
  <img src="./public/assets/app-icon.png" width="88" height="88" alt="CrystalTranslate Icon" />
</p>

<p align="center">
  <strong>选中文字，按一下 Alt，原地变成英文</strong><br/>
  Tauri v2 (Rust) + React 19
</p>

---

## 能做什么

- **原地翻译**：在任意输入框里选中文字，按一下 `Alt`，文字原地变成译文。中文变成你选的语言，外文变成中文。
- **随时撤回**：按 `Ctrl+Z` 回到原文。
- **不怕误触**：没选文字、长按或按 `Alt+Tab` 都不触发；翻译途中打字或切换窗口就不替换，改为复制译文；失败时原文不动，并说明原因。
- **多种语言**：英、繁、日、韩、法、德、西、葡、意、俄、越、泰。可以再设一个触发键，直接翻译成另一种语言。
- **看网页**：不能修改的文字，选中后按 `Alt+Q` 用悬浮卡看译文。
- **不弄丢剪贴板**：翻译后还原你原来复制的文字、图片和文件。
- **术语库**：人名、产品名按你写的译法来。
- **省内存**：后台约 10 MB，界面用到才加载。
- **按了没反应？** 打开自检，会告诉你原因和解决办法。

默认用 Google 和必应，不需要密钥，选中的文字可能会发给两家。也可以换成 DeepL、AI 模型（DeepSeek、OpenAI、Gemini 等），或者完全在本机运行的模型。

---

## 下载与安装（面向普通用户）

前往本仓库 **Releases** 页面下载对应版本：

1. **标准安装版（推荐）**：下载 `CrystalTranslate_x.x.x_x64-setup.exe`，双击按中文向导完成安装，开箱即用无需配置任何 API Key。
2. **绿色免安装便携版**：下载 `CrystalTranslate_x.x.x_x64-portable.zip`，解压到任意目录运行 `CrystalTranslate.exe`（内置 `portable.flag`，所有配置与历史保存在同目录 `user_data/` 中，可直接拷走分享）。

---

## 可选进阶：让 AI 帮你安装与下载本地离线翻译模型

本软件不强制任何本地大模型；如果你希望在电脑显卡（如 RTX 2060 / 3060 / 4060 等）上离线翻译：

- **方式 A（在软件里装）**：打开 `高级设置 → 引擎与模型 → 本地模型`，点模型旁边的「安装」。
- **方式 B（让 AI 助手装）**：点「复制给 AI 助手的说明」，或直接对你的 AI 助手（Antigravity / Cursor / Claude Code 等）说：
  > 请阅读 `AI_INSTALL_GUIDE.md` 和 `resources.manifest.json`，帮我检测显卡并自动安装最适合的本地离线翻译模型，装好后配置进 CrystalTranslate。

---

## 开发

需要 Windows 10/11 (x64)、Node.js 20+、Rust 和 Visual Studio C++ Build Tools。

```powershell
npm.cmd install
npx.cmd tauri dev
```

架构、约定和测试方法在 [CLAUDE.md](CLAUDE.md)，需求在 [docs/需求.md](docs/需求.md)。

---

## 开源协议

本项目基于 [MIT License](./LICENSE) 开源，欢迎 Star、Fork 与分享。
