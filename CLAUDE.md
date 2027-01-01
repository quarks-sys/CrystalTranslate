# CLAUDE.md · CrystalTranslate (晶译) Engineering Guide

This guide defines the architecture, non-negotiable engineering invariants, UI design rules, and verification commands for Claude when editing or reviewing `quarks-sys/CrystalTranslate`.

## 1. Project Overview & Tech Stack
- **Desktop Framework**: Tauri v2 (Rust backend in `src-tauri/` + React 19 / TypeScript / Tailwind CSS v4 multi-window frontend in `src/`).
- **Windows Architecture**:
  - `main` (`index.html`): Frameless `1280x840` console & settings center (`decorations: false`).
  - `popup` (`popup.html`): Transparent always-on-top floating translation card near cursor (`decorations: false`, `transparent: true`, `skipTaskbar: true`).
- **Core Capabilities**:
  - Global hold-key + mouse drag/double-click selection translation (`WH_KEYBOARD_LL` + `WH_MOUSE_LL`).
  - Two-stage selection capture: Windows UI Automation (`TextPattern::GetSelection`) first, safe clipboard fallback with modifier neutralization and restoration second.
  - In-place sentence replacement (`Ctrl+V` into recorded `last_source_hwnd`) + global right-click 1-click undo (`Ctrl+Z` + clipboard backup).
  - Microsecond Simplified / Traditional / English script detection (`zhconv` differential fingerprint) + bidirectional & dual-column routing.
  - Hybrid 3-tier translation engines: offline `zhconv` OpenCC (`<1ms`), 4-channel keyless online failover (Google GTX -> Google `clients5` -> Bing `cn.bing.com/ttranslatev3` -> MyMemory + native WinINet proxy detection), and optional Cloud/Local LLM streaming (DeepL, OpenAI-compatible, Gemini, Ollama).
  - AI-assisted optional resource deployment (`resources.manifest.json`, `scripts/install-resources.ps1`, `AI_INSTALL_GUIDE.md`).

## 2. Critical Windows & Runtime Invariants (DO NOT BREAK)
1. **Low-Level Hooks (`src-tauri/src/hook/mod.rs`)**:
   - Hook callbacks MUST stay lock-free / `< 0.1ms` and never run I/O, UIA, clipboard, or HTTP inline. Offload work through the unbounded channel.
   - Always ignore injected events (`LLKHF_INJECTED` / `LLMHF_INJECTED` / `SYNTHETIC_EXTRA_INFO`).
   - Preserve `0x00E8` dummy scancode injection on Alt release after selection gestures so Windows menu bars are not focused.
   - Preserve global `VK_ESCAPE` dismissal while `is_popup_visible()` is true.
2. **Floating Popup Close & Click Reliability (`src-tauri/src/window/popup.rs` & `src/components/popup/PopupApp.tsx`)**:
   - **Never lock `WS_EX_NOACTIVATE` permanently** on the popup HWND (WebView2 drops DOM button clicks when permanently non-activatable). Achieve non-focus-stealing appearance via `ShowWindow(hwnd, SW_SHOWNOACTIVATE)` + `SetWindowPos(..., SWP_NOACTIVATE | SWP_SHOWWINDOW)` instead.
   - `hide_popup()` MUST invoke direct Win32 `ShowWindow(hwnd, SW_HIDE)` + `SetWindowPos(..., SWP_HIDEWINDOW)` in addition to `window.hide()`.
   - `resize_popup_preserve_anchor()` MUST early-return when `!is_popup_visible()`.
   - Keep `data-tauri-drag-region` strictly on an empty center spacer div in `PopupApp.tsx` — never wrap interactive buttons inside `data-tauri-drag-region`.
3. **Online Failover (`src-tauri/src/engines/online.rs`)**:
   - Do not reintroduce the retired `edge.microsoft.com/translate/auth` endpoint (returns HTTP 404).
   - Keep native Windows WinINet registry proxy detection (`ProxyEnable` + `ProxyServer`) intact.

## 3. Crystal UI Spec Visual Rules (Mandatory)
Every UI change MUST pass `node scripts/spec-audit.mjs` and adhere to:
- **Zero `font-black` (`900`)**: Chinese desktop typography uses only weights `400 / 500 / 600 / 700` with `tabular-nums` for KPIs.
- **Zero colored system Emoji in UI code**: Use `lucide-react` fine-line icons exclusively.
- **Zero native `<select>` elements**: Always use `PortalSelect` (`createPortal(..., document.body)` + `fixed z-[9999]`) so dropdowns never clip inside `backdrop-filter` liquid glass cards.
- **Zero hardcoded light background/dark text classes on `index.html` `<body>`**: All colors derive from root CSS variables (`--bg`, `--text`, `--accent`, `--accent-fill`, `--accent-btn-text`, `--accent-text`) via `src/lib/colorEngine.ts` and `src/lib/themes.ts`.
- **Anti-"dead white frame" border rule**: Light mode uses `rgba(44, 30, 48, 0.075)`, dark mode uses `rgba(255, 255, 255, 0.13)`.
- **Radius linkage**: Use `var(--r-card)`, `var(--r-btn)`, `var(--r-input)`, `var(--r-pill)` instead of hardcoding `rounded-full` on buttons/cards.
- **Sidebar & Settings discipline**: Keep all 6 primary nav items visible without clipping at `1280x840`; keep deep appearance controls inside `AppearanceDrawer`.

## 4. Build, Audit & Test Commands
Run these before opening or merging any PR:
```bash
# Frontend type-check & production build (use npm.cmd on Windows PowerShell)
npm run build

# Crystal UI Spec static compliance gate (must exit 0)
node scripts/spec-audit.mjs

# Rust unit tests (fast offline suite)
cd src-tauri && cargo test

# Optional live online translation smoke test (requires network)
cd src-tauri && cargo test live_online_smoke -- --ignored --nocapture
```

Windows release packaging (NSIS installer + Portable ZIP into `release/`):
```powershell
powershell -ExecutionPolicy Bypass -File scripts/package-release.ps1
```
