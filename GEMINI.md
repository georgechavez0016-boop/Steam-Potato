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
| `src-tauri/src/main.rs` | App setup, tray, windows, Tauri commands |
| `src-tauri/src/input.rs` | SDL3 loop: combo, menu navigation, Mouse mode, trackpads, haptics |
| `src-tauri/src/state.rs`, `config.rs`, `settings.rs`, `migrate.rs` | Shared state, `config.json` load/validate, Settings page backend, data-folder migration from the old name |
| `src-tauri/src/updates.rs` | Auto updates (tauri-plugin-updater) |
| `src-tauri/src/remote.rs` + `src-tauri/phone/` | Phone remote: hand-rolled HTTP + WebSocket server on the LAN (port 47800+), QR pairing, phone web page |
| `src-tauri/src/steamfix.rs`, `steamfix_edit.rs`, `vdf.rs`, `win/steamfix.rs` | Steam layout fix switch (Help > Steam setup): finds Steam's Desktop Layout files, applies the two fixes, backup/Undo, closes and restarts Steam and checks it's back on screen. `vdf.rs` reads/writes Valve's text KeyValues files |
| `src-tauri/src/win/` | Windows-only pieces: apps/icons, window switching (`wins.rs`), audio, Bluetooth, display/HDR, power, wake, media (SMTC), Steam/Big Picture detection, input injection, DevTools (`cdp.rs`) for Discord/YouTube |
| `ui/` | Menu (`index.html`, `app.js` + one file per tab), `keyboard.html` (on-screen keyboard), `toast.html` (pop-ups), `themes.css` |
| `docs/spec.md`, `docs/roadmap.md` | v1 spec and milestones M0-M5 |
| `docs/setup-guide.md` | User guide (install, Steam settings, wake, Discord, troubleshooting) |
| `docs/releasing.md`, `docs/updates.md` | How releases and the updater work |
| `.github/workflows/release.yml` | Builds the NSIS installer on a Windows runner |

## Branches

- **`claude/v1-build` is where all current work lives.** Feature branches were
  cut from it and merged back by pull request. `main` was last synced at
  preview 29; a PR brings it up to date (see the PR list).
- `preview-NN` branches are what each test build was made from (sometimes
  v1-build plus an unmerged PR). They are throwaway.
- Suggested from here: merge v1-build into `main`, then branch new work from
  `main` and open PRs into it.

## Build and test

- Normal Windows build: Rust stable + Tauri 2 prerequisites, then
  `cd src-tauri && cargo tauri build`. Installer lands in
  `src-tauri/target/release/bundle/nsis/`.
- Quick check without Windows: `cargo check` works on Linux only for
  non-`win` code; the Windows modules need the Windows target. Previews were
  cross-compiled from Linux with mingw:
  `rustup target add x86_64-pc-windows-gnu`, set
  `CC/CXX/AR_x86_64_pc_windows_gnu=x86_64-w64-mingw32-*`, then
  `cargo build --release --target x86_64-pc-windows-gnu`, and ship
  `WebView2Loader.dll` next to the exe.
- Set `SP_BUILD=preview-NN` in the environment when building a test build, or
  Settings > About shows "(dev build)".
- Test builds were handed over as zips named `steamed-potato-preview-NN.zip`
  (last one: **preview 54**, the Steam layout fix switch). Keep numbering
  from 55 so George's notes line up.
- Code standards (`.claude/code-standards.local.md`): files under 400 lines
  (Rust up to 600 soft / 800 hard), functions under 50 lines, complexity
  under 15.
- There is no automated test suite. Verification is George on his TV PC.
  Write down a short "what to check" list with every preview.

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
1. Make the updater signing key on his PC, add the GitHub secrets
   `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and
   put the public key in `tauri.conf.json` (`plugins.updater.pubkey` is
   `REPLACE_ME`; the app skips update checks until then). Steps:
   `docs/updates.md`. Never commit the private key.
2. Make the repo public by launch.
3. Change the README's pre-release line, bump the version, tag `v1.0.0`
   (`docs/releasing.md`).

Untested on real hardware:
- Xbox and Switch pads (#9), pairing a second Bluetooth pad (#19).
- Preview 52 (phone remote: LAN-only peers, "set network to Private" note).
- Preview 54 (Steam layout fix switch): apply, Undo and cancel passed on
  George's PC in preview 53; 54 only changes where the menu lands after.
- Installer: clean install, uninstall both ways, install over a preview (#30).
- Two-week couch test (#31), footprint checks (#32).

GitHub issues (open on 21 Dec 2026): M3 #19, #20; M4 #23, #25, #28; M5 #9,
#29-#33; backlog #35-#38, #40, #41, #43. Several of these are already built
(#20 low battery, #23 Watch, #25 sound output, #28 wake check, #29 release
CI, #40 updates). Check with George before closing them.

Backlog after v1: performance chip, profiles, recent games row / game
launcher, quick shelf overlay, iPhone casting.
