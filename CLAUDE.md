# CLAUDE.md · CrystalTranslate (晶译) Engineering Guide

This guide defines the architecture, non-negotiable engineering invariants, UI design rules, and verification commands for Claude when editing or reviewing `quarks-sys/CrystalTranslate`.

## 1. Project Overview & Tech Stack
- **Desktop Framework**: Tauri v2 (Rust backend in `src-tauri/` + React 19 / TypeScript / Tailwind CSS v4 multi-window frontend in `src/`).
- **Windows Architecture**:
  - `main` (`index.html`): Frameless `1280x840` console & settings center (`decorations: false`).
  - `popup` (`popup.html`): Transparent always-on-top floating translation card near cursor, opened by `Alt+Q` or when `directReplace` is off (`decorations: false`, `transparent: true`, `skipTaskbar: true`).
  - Both windows have `create: false` and are built by `src-tauri/src/window/manager.rs` only when used, then released (main 10 s after closing, popup 60 s after hiding). Never assume a window exists. Send page messages through `Page::deliver`, and never build a window inside a sync command or event handler (deadlock).
- **Core Capabilities**:
  - **Default flow, like an input method** (`src-tauri/src/replace.rs`): select text, tap `Alt` (or hold it while selecting), and the selection becomes its translation in place. No popup. Driven by `WH_KEYBOARD_LL` + `WH_MOUSE_LL`.
  - Popup flow only: two-stage selection capture, Windows UI Automation (`TextPattern::GetSelection`) first, safe clipboard fallback with modifier neutralization and restoration second.
  - In-place replacement copies and pastes through `capture/clipboard.rs`, which restores the whole clipboard, images and files included.
  - Undo with the configurable `undoHotkey` (default `Ctrl+Z`, passed through to the target app, never registered globally). Right-click undo exists but is off by default.
  - Microsecond Simplified / Traditional / English script detection (`zhconv` differential fingerprint) + bidirectional & dual-column routing.
  - Hybrid 3-tier translation engines: offline `zhconv` OpenCC (`<1ms`), keyless online channels (Google `clients5`/GTX and Bing `cn.bing.com/ttranslatev3` raced with a staggered start, then MyMemory; native WinINet proxy detection; long text split into parts), and optional Cloud/Local LLM streaming (DeepL, OpenAI-compatible, Gemini, Ollama).
  - AI-assisted optional resource deployment (`resources.manifest.json`, `scripts/install-resources.ps1`, `AI_INSTALL_GUIDE.md`).

## 2. Critical Windows & Runtime Invariants (DO NOT BREAK)
1. **Low-Level Hooks (`src-tauri/src/hook/mod.rs`)**:
   - Hook callbacks MUST stay `< 0.1ms`, keep their state in atomics (the only lock is a short read of `SETTINGS`), and never run I/O, UIA, clipboard, or HTTP inline. Offload work through the unbounded channel.
   - Always ignore injected events (`LLKHF_INJECTED` / `LLMHF_INJECTED` / `SYNTHETIC_EXTRA_INFO`). Only debug builds started with `CRYSTAL_TEST_INPUT` accept simulated keys, for end-to-end tests.
   - After a gesture, swallow the real Alt release and send the unassigned key `0xE8` followed by our own Alt release (`release_alt_without_menu`), so Windows menu bars are not focused.
   - A lone tap translates only right after a selection; long holds and combinations such as Alt+Tab must keep their normal meaning.
   - Preserve global `VK_ESCAPE` dismissal while `is_popup_visible()` is true.
2. **In-place replacement (`src-tauri/src/replace.rs`)**:
   - Never paste if the user typed, clicked or switched windows meanwhile, or into a terminal; copy the translation and notify instead.
   - Every failure leaves the original text untouched and shows a notification.
   - The light around the input box (`src-tauri/src/light/`) is a native click-through window that must never take focus, load a page or delay the translation. It disappears as soon as another window comes to the front, and it checks the line around the box on the screen in every frame: the box grows and shrinks with its text, and the light must never stay behind.
3. **User data (`config.rs`, `storage.rs`)**:
   - Never overwrite a settings file or database that cannot be read; keep the damaged original and always start.
   - Write JSON without a byte order mark.
   - The disk cache must follow history deletion and the "save history" switch.
4. **Floating Popup Close & Click Reliability (`src-tauri/src/window/popup.rs` & `src/components/popup/PopupApp.tsx`)**:
   - **Never lock `WS_EX_NOACTIVATE` permanently** on the popup HWND (WebView2 drops DOM button clicks when permanently non-activatable). Achieve non-focus-stealing appearance via `ShowWindow(hwnd, SW_SHOWNOACTIVATE)` + `SetWindowPos(..., SWP_NOACTIVATE | SWP_SHOWWINDOW)` instead.
   - `hide_popup()` MUST invoke direct Win32 `ShowWindow(hwnd, SW_HIDE)` + `SetWindowPos(..., SWP_HIDEWINDOW)` in addition to `window.hide()`.
   - `resize_popup_preserve_anchor()` MUST early-return when `!is_popup_visible()`.
   - Keep `data-tauri-drag-region` strictly on an empty center spacer div in `PopupApp.tsx` — never wrap interactive buttons inside `data-tauri-drag-region`.
5. **Online Failover (`src-tauri/src/engines/online.rs`)**:
   - Do not reintroduce the retired `edge.microsoft.com/translate/auth` endpoint (returns HTTP 404).
   - Reuse HTTP clients; do not build one per request. Pause a channel after HTTP 429 instead of retrying it.
   - Keep native Windows WinINet registry proxy detection (`ProxyEnable` + `ProxyServer`) intact.

## 3. UI Rules
The look is settled: calm, flat, readable. Keep it, and do not restyle existing screens unless asked. Within these rules, use your own judgment. The user's decisions behind them are in `docs/本地需求记录.md` (「界面风格」 and 「新手首页」); values live in `src/styles/tokens.css`.

**Look**
- White or dark surfaces with thin borders. No glass, no decorative gradients or shadows. Color only carries meaning (switches, primary button, status).
- Already in place, keep but do not spread: the accent gradient (`--accent-fill`), the faint light-mode sidebar tint, and the small shadows on popovers, switches and selected segments.
- The light around a border (`WaitingLight`) means "translating" and nothing else, apart from its preview in the settings. It is a reminder, not a show: the translation never waits for it, a quick answer only makes it glow briefly, and every light dies away over 0.8 s. Its strength, colors and speed are those of border-beam, soft on purpose: do not make it stronger. It is removed from the page when idle.
- Take colors and radii from the variables in `tokens.css`, never hardcoded. Appearance is only light, dark or system (`src/lib/appearance.ts`); check both light and dark.
- Text is at least 12px, weight 400 to 700, with contrast of at least 4.5:1 for small helper text.
- Icons come from `lucide-react`, no emoji. Setting rows have no icon, and their controls align right.
- Dropdowns use `PortalSelect`, so cards never clip them.

**Use**
- Write for people who are new to computers: plain words, no implementation details.
- The home page holds six items; everything else is under 高级设置. Each setting is editable in exactly one place.
- At most one primary button per page.
- Reset and clear history need a second click within 4 seconds; reset backs up the old settings first.
- No button may be pushed out of view at the smallest window (960×680) or the narrowest popup (340px).

`node scripts/spec-audit.mjs` checks only weight 900, emoji, native `<select>` and classes on `<body>`. Passing it does not prove the rest.

## 4. Build, Audit & Test Commands
Run these before opening or merging any PR:
```bash
# Frontend type-check & production build (use npm.cmd on Windows PowerShell)
npm run build

# Static UI check (must exit 0)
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
