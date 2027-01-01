# 晶译 (CrystalTranslate)

Windows app: select text in any program, press `Alt`, and it turns into its translation in place. Tauri 2 (Rust in `src-tauri/`), React 19 and Tailwind 4 in `src/`. The users are beginners, and the owner speaks Chinese and is not a programmer.

- **What it must do now:** `docs/需求.md`. Update it before changing behavior.
- **Why, measurements, and what already failed:** `docs/开发记录.md`. Read 「踩过的坑」 before touching the hook, the clipboard, the light or the windows.

## Working here
- Work and test locally. Push, package or publish only when the owner asks for it in words.
- The owner starts the app with a desktop shortcut that runs `scripts/start-dev.ps1`: it compiles this folder and starts `src-tauri/target/daily/crystal-translate.exe`. After a change, let them start it that way. Use `npx.cmd tauri dev` only while developing, then stop it.
- Never test with the owner's data. A folder `user_data` next to the program makes it use that instead of `%APPDATA%`.
- Several sessions may work here at once. Check `git status` and `git worktree list` first, and use a worktree for larger work.

## Map
| Path | Job |
|---|---|
| `src-tauri/src/replace.rs` | The main flow: copy, translate, paste |
| `src-tauri/src/hook/` | Keyboard and mouse hooks, `keys.rs` has the testable logic |
| `src-tauri/src/capture/` | Selected text, clipboard, which program is in front |
| `src-tauri/src/engines/` | `mod.rs` picks the service; `online.rs`, `llm.rs`, `opencc.rs`, `glossary.rs`, `explain.rs` (errors in plain words) |
| `src-tauri/src/lang/` | Detection, `table.rs` lists every language, `router.rs` picks the target |
| `src-tauri/src/light/` | The light around the input box |
| `src-tauri/src/window/` | `manager.rs` creates and releases windows, `popup.rs` places the card |
| `src-tauri/src/config.rs`, `storage.rs` | Settings; history, glossary and cache |
| `src-tauri/src/diagnosis.rs`, `system.rs`, `update.rs` | Self-check, running programs, newer versions |
| `src/pages/`, `src/components/` | Interface. `src/lib/defaults.ts` holds the language and key lists |

## Do not break
**Hooks.** Callbacks stay under 0.1 ms: atomics and a short read of `SETTINGS`, no I/O, clipboard, UI Automation or network. Ignore injected input, except in debug builds with `CRYSTAL_TEST_INPUT`. Swallow the real Alt release after a gesture and send `0xE8` plus our own release, or menus open. Windows drops hooks silently, so keep the check that installs them again. Never trust a remembered "key is held" without asking Windows.

**Replacing.** Never paste if the user typed, clicked or switched windows, or into a terminal; copy and notify instead. Every failure leaves the text untouched and says why. An incomplete AI answer is a failure. `Ctrl+Z` is never registered globally.

**Privacy.** No source text, translation or key in logs, notifications or errors. Use `request_error` for network errors, because addresses contain them. Deleted history must leave the disk, and nothing is written while 「保存历史」 is off.

**User data.** Never overwrite a settings file or database that cannot be read; keep the original and always start. JSON without a byte order mark.

**Windows.** A window may not exist: both are created on demand by `manager.rs` and released. Never create one inside a sync command or event handler. Never change global shortcuts inside a shortcut handler. Send page messages through `Page::deliver`.

**Card.** Never set `WS_EX_NOACTIVATE` permanently, or clicks get lost. `hide_popup` needs the direct Win32 calls too. Keep `data-tauri-drag-region` on the empty spacer only.

**Light.** Native and click-through. It never takes focus, loads a page or delays the translation, and it never stays behind when the box moves. Same look as border-beam; do not make it stronger.

**Services.** Reuse HTTP clients. Pause a channel after 429. `edge.microsoft.com/translate/auth` is dead.

## Interface
Settled look: calm, flat, readable. Do not restyle existing screens unless asked.
- Write for beginners, in plain Chinese, without technical terms. Errors say what to do.
- The home page holds six items, the rest is under 高级设置. Each setting is editable in one place only.
- Thin borders, no glass, no decorative gradients or shadows. Color only carries meaning. Keep the existing `--accent-fill`, sidebar tint and small shadows, but do not spread them.
- Colors and radii come from `src/styles/tokens.css`. Check light and dark.
- Text at least 12px, weight 400 to 700, contrast at least 4.5:1. Icons from `lucide-react`, no emoji. Dropdowns use `PortalSelect`.
- At most one primary button per page. Reset and clear need a second click.
- Nothing may be pushed out of view at 960×680 or in a 340px card.

## Checks
Run before committing:
```bash
npx.cmd tsc --noEmit
node scripts/spec-audit.mjs
cd src-tauri && cargo test --lib
```
With real keys and the real pages, in a window of its own, about 4 minutes. It waits until the computer is idle:
```bash
npx.cmd tauri build --debug --no-bundle
python scripts/e2e/run.py            # or only: keys light faults card pages model
```
Do not test in Edge: a new profile signs in to the owner's Microsoft account.

## Release, only when asked
1. Same version in `package.json`, `package-lock.json`, `src-tauri/Cargo.toml` and `tauri.conf.json`. Add a row to 「版本」 in `docs/开发记录.md`.
2. Push `main`, then `gh release create vX.Y.Z --prerelease` **without files**. `.github/workflows/release.yml` builds for about 10 minutes and attaches them.
3. Download those files and test install, upgrade from the last version, and uninstall. Move the owner's data aside first and put it back afterwards.
4. Put their SHA-256 into the notes. Write notes for beginners, in Chinese.
