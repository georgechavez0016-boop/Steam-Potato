# Handoff notes for Gemini (and any other coding assistant)

Read this first. It covers what the README and `docs/` don't: the owner's
design decisions, how previews are built and tested, lessons learned the hard
way, and what is still open. Written 21 Dec 2026, when work moved over from
Claude Code.

## What this is

**Steamed Potato** is a Windows tray app for gaming PCs plugged into a
living-room TV. It is always running; holding **Back + Start** on any
controller opens a 10-foot, controller-only menu over whatever is on screen.
The north star: sit on the sofa, power on the PC, and do everyday PC and media
things with a gamepad.

- Stack: **Rust + Tauri 2** (WebView2), plain HTML/CSS/JS UI in `ui/` (no
  framework, no bundler, no npm). Controller input through **SDL3**
  (`sdl3-sys`, built from source, static).
- Owner: George (GitHub `georgechavez0016-boop`). He tests every change on
  his own PC before it is merged. Target: **public v1 by 31 Jan 2027**.
- The old name was "Steam Potato"; the repo keeps that name, everything the
  user sees says **Steamed Potato** (exe `Steamed Potato.exe`, data folders
  `%APPDATA%\SteamedPotato` and `%LOCALAPPDATA%\SteamedPotato`, HKCU Run value
  `Steamed Potato`). Don't reintroduce "Steam Potato" in user-facing text.

## Where things are

| Path | What |
| --- | --- |
| `src-tauri/src/main.rs`, `commands.rs` | App setup, tray, windows, and Tauri commands |
| `src-tauri/src/actions/` | Menu show/hide/watchdog (`mod.rs`), Discord/YouTube webviews (`webviews.rs`), OSK & CDP typing (`keyboard.rs`), toasts (`toasts.rs`) |
| `src-tauri/src/input.rs`, `input_nav.rs` | SDL3 loop: combo, menu navigation, Mouse mode, trackpads, haptics |
| `src-tauri/src/state.rs`, `config.rs`, `settings.rs`, `migrate.rs` | Shared state, `config.json` load/validate/atomic save, Settings page backend, data-folder migration from the old name |
| `src-tauri/src/updates.rs` | Auto updates (tauri-plugin-updater) |
| `src-tauri/src/remote/` + `src-tauri/phone/` | Phone remote: hand-rolled HTTP + WebSocket server on the LAN (`mod.rs`, `proto.rs`, port 47800+), QR/PIN pairing with backoff, phone web page |
| `src-tauri/src/steamfix.rs`, `steamfix_edit.rs`, `vdf.rs`, `win/steamfix.rs` | Steam layout fix switch (Help > Steam setup): finds Steam's Desktop Layout files, applies the two fixes, backup/Undo, closes and restarts Steam and checks it's back on screen. `vdf.rs` reads/writes Valve's text KeyValues files |
| `src-tauri/src/win/` | Windows-only pieces: apps/icons, window switching (`wins.rs`), audio, Bluetooth, display/HDR, power, wake, media (SMTC), Steam/Big Picture detection, input injection, DevTools (`cdp.rs`) for Discord/YouTube |
| `ui/` | Menu (`index.html`, `app.js` + one file per tab), `styles.css`, `layers.css`, `themes.css`, `keyboard.html` (on-screen keyboard), `toast.html` (pop-ups) |
| `docs/spec.md`, `docs/roadmap.md` | v1 spec and milestones M0-M5 |
| `docs/setup-guide.md` | User guide (install, Steam settings, wake, Discord, troubleshooting) |
| `docs/releasing.md`, `docs/updates.md` | How releases and the updater work |
| `.github/workflows/ci.yml`, `release.yml` | Windows PR CI (`cargo test`, `cargo clippy`, version parity) and signed NSIS installer release workflow |

## Branches

- **`main` is where all current work lives** (synced through PR #77: PR #73
  Preview 55 hardening, PR #75 idle UI sleep, PR #76 setup page 2 callouts +
  D-pad clearance, PR #77 Steam setup `Done` status capsule). Branch new work
  from `main` and open PRs into it; George merges after testing/review.

## Build and test

- **Windows-only until after v1.0** (Linux app support is deferred post-1.0).
- Normal Windows build: Rust stable + Tauri 2 prerequisites, then
  `cd src-tauri && cargo tauri build`. Installer lands in
  `src-tauri/target/release/bundle/nsis/`.
- Test installers can also be built on GitHub's `windows-latest` runner via
  **Actions → Release → Run workflow** on `main` (produces a signed NSIS
  `x64-setup.exe` artifact without publishing a release).
- Set `SP_BUILD=preview-NN` in the environment when building a manual preview,
  or Settings > About shows "(dev build)". Last preview: **preview 55** (PR #73
  hardening + refactor). Keep numbering from 56 if cutting manual previews.
- Code standards (`.claude/code-standards.local.md`): files under 400 lines
  (Rust up to 600 soft / 800 hard), functions under 50 lines, complexity
  under 15. All Rust files are currently ≤ 485 lines and all UI files ≤ 338.
- Automated PR checks run on `windows-latest` (`.github/workflows/ci.yml`:
  `cargo test --locked`, `cargo clippy --locked --all-targets`, and
  `Cargo.toml`/`tauri.conf.json` version parity). Real hardware verification is
  still George on his TV PC — write a short "what to check" list with every
  preview.

## Owner's decisions (don't undo without asking)

- **Menu combo:** hold Back + Start (configurable in `config.json`; validated
  on load). He accepts the clash with emulator quit hotkeys.
- **Steam Big Picture always wins.** When Big Picture is open or comes back
  after wake, it stays in front; the menu steps aside.
- **Low-battery pop-ups** for every controller, except a Steam Controller 2
  while Big Picture is open (Steam already warns).
- **Look:** modern, minimal, shape tells the widget type: capsules top-right =
  status (controller chips with outline + battery), wide card top-left = live
  (Now Playing / music card), squares = launch tiles, circles in the bottom
  dock = actions, text tabs = places. Min text 22 px at 1080p.
- **Themes:** Frosted glass (default), Classic, Bold colour blocks, switched in
  Settings. The on-screen keyboard and pop-ups follow the theme.
- **Settings/Help** open from a Start tap (an options panel with Settings,
  Help, Copy diagnostics). First run uses full-screen setup steps.
- **Watch tiles** open the real site/app and switch on Mouse mode
  automatically (per-tile Mouse mode toggle with Y). YouTube opens the TV
  layout. No bundled company logos: icons come from the site or Windows shell
  at run time.
- **Discord** is Discord's own web app inside the menu (no RPC). Mic and
  camera are auto-allowed for discord.com only.
- **Phone remote:** three tabs (Trackpad, Keyboard, Remote). QR pairs at once;
  a typed address needs a 4-digit code. Only LAN peers are answered.
- **Power circle:** Sleep, Restart, Shut down; Restart and Shut down need
  hold-A.
- **Code signing is deferred.** v1 ships unsigned with a SmartScreen note in
  the docs.
- **Parked:** YouTube ad blocking, TV power/input control (CEC), Discord voice
  issue on George's own network (not an app bug).
- Any new UI: show George mockups (2-3 options) and let him pick before
  building it.

## Lessons learned (each cost a debugging session)

- **Never create a scheduled task for autostart.** Microsoft Defender flagged
  the unsigned exe (`Behavior:Win32/Persistence.A!ml`), quarantined it and
  deleted the task. Autostart is only the HKCU Run value, re-written on each
  launch.
- **Never hide Tauri's helper windows** (`Tao Thread Event Target`, etc.) with
  `ShowWindow(SW_HIDE)`. It killed the combo and the tray. Only touch windows
  of class `Tauri Window`.
- All Tauri commands are `async`, and webviews are built on spawned threads. A
  sync command that built the Discord webview deadlocked the whole app.
- Wake detection uses `GetTickCount64 - QueryUnbiasedInterruptTime`, plus a
  20 s gap backup for Modern Standby. Wall-clock gaps gave false "woke up"
  pop-ups.
- A broken `config.json` must never be silently replaced: the app shows a
  notice with line and column, and Settings won't overwrite it.
- **In Discord, never send Enter while testing.** It posts a real message in
  George's server. Typing uses DevTools `insertText` (`win/cdp.rs`).
- Steam's "Action Set Activated" toast and right stick moving the mouse come
  from Steam Desktop Layout, not the app. Help > Steam setup has a switch
  that fixes both (and the setup guide has the manual steps). How Steam
  stores it, checked on George's PC in Dec 2026: Desktop Layout = app id
  `413080`; `Steam Controller Configs\<account>\config\configset_controller_<type>.vdf`
  has `"413080" { "autosave" "1" }` once edited, and the layout is
  `config\413080\controller_<type>.vdf`; unedited, Steam uses
  `controller_base\desktop_<type>.vdf`. A Steam Controller 2 ("triton") uses
  the Steam Deck's **neptune** files. "None" on a stick is stored as
  `"right_joystick inactive"` in each preset's `group_source_bindings`.
  Steam must be closed while these files are written (it overwrites them),
  so the switch closes Steam with `steam.exe -shutdown` and restarts it.
  The format is undocumented: re-check after big Steam updates.
- Steam Controller 2: SDL 3.4.22's driver reports both trackpads, clicks and
  battery. Trackpad haptics are sent as HID output report `0x82`
  `[side, cmd, gain]` (side 0 left, 1 right, 2 both) through a second
  `SDL_hid` handle; feature reports didn't work.
- The updater can't work while the repo is private (release downloads need to
  be anonymous).

## What's left before public v1

Owner to-dos:
1. ~~Make the updater signing key, add GitHub secrets, and set `pubkey` in
   `tauri.conf.json`~~ — **Done 21 Dec 2026** (secrets set, pubkey committed in
   PR #73, signed test installer built & installed via Release run `#50829928429`).
2. Make the repo public by launch (required for anonymous auto-update downloads).
3. Change the README's pre-release line, bump `version` to `1.0.0` in both
   `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, and tag `v1.0.0`
   (`docs/releasing.md`).

Verified on TV PC (21 Dec 2026):
- **Idle WebView2 RAM (PR #75, build `#50850895044`):** Passed — paused 10 s
  `tick` and hidden DOM rebuilds while asleep (`hidden`, `mouse`, `media`);
  15-min check showed Private Commit dropping `-3.51 MB` across all 8 processes
  (`-2.33 MB` on menu renderer), confirming no leak.
- **Setup page 2 controller diagram (PR #76, build `#50850895044`):** Passed —
  Option B `Back`/`Start` pill badges + vertical stems and D-pad clearance fix
  verified on TV PC.
- **Installer/uninstaller (#30):** Passed both uninstall passes (keep data vs
  delete data) + reinstall + clean first-run setup; issue #30 closed.

Active / remaining on real hardware (as of 21 Dec 2026 — approaching two-week
couch test):
- **PR #77 (Help > Steam setup `Done` capsule):** Merged on `main`; spot-check
  on next test build when Steam's Desktop Layout is already set without backup.
- Preview 54 (Steam layout fix switch): apply, Undo and cancel passed in
  preview 53; 54 only changes where focus lands after Steam restarts.
- Xbox and Switch pads (#9), pairing a second Bluetooth pad (#19).
- **Two-week couch test (#31)** — next major milestone before v1.0.0.

GitHub issues (as of 21 Dec 2026):
- Closed after TV-PC verification: #20, #23, #25, #28, #29, #30, #32.
- Still open for v1: #9, #19, #31, #33, #40 (updater code built; waiting on
  public repo + v1.0.0 release). Check with George before closing issues.
- Backlog after v1: #35 performance chip, #36 profiles, #37 unified game
  launcher, #38 quick shelf overlay, #41 Lock in Power menu, #43 iPhone casting.
