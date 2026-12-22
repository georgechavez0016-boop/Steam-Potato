<p align="center">
  <img src="ui/logo.svg" width="120" alt="Steamed Potato logo: a baked potato shaped like a gamepad">
</p>

<h1 align="center">Steamed Potato</h1>

<p align="center">
  A gamepad-first 10-foot menu for Windows PCs on living-room TVs.<br>
  Sit down, power on the PC, and run everyday apps and media from the sofa with just a controller.
</p>

<p align="center">
  <a href="https://github.com/georgechavez0016-boop/steam-potato/releases/latest"><img src="https://img.shields.io/github/v/release/georgechavez0016-boop/steam-potato?label=release&color=6FD08C" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011%20(64--bit)-0078D6" alt="Windows 10/11 64-bit">
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri%202%20%2B%20SDL3-F2B544" alt="Built with Rust, Tauri 2, and SDL3">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-9AA6B8" alt="MIT Licence"></a>
</p>

<p align="center">
  <a href="https://github.com/georgechavez0016-boop/steam-potato/releases/latest"><b>Download</b></a> ·
  <a href="docs/setup-guide.md"><b>Setup guide</b></a> ·
  <a href="docs/setup-guide.md#troubleshooting"><b>Troubleshooting</b></a> ·
  <a href="https://github.com/georgechavez0016-boop/steam-potato/issues"><b>Report a bug</b></a>
</p>

![Steamed Potato's Home screen in Smoked Obsidian frosted glass: Now Playing card, pinned app tiles, clock, controller battery chip, and floating glass dock](docs/images/demo-home.webp)

## What it does

Windows is hard to use from the sofa. Steam Big Picture is great for games,
but the moment you need to close a frozen game, switch sound to your headset,
answer Discord, launch a streaming service, or put the PC to sleep, you're
reaching for a mouse. Steamed Potato fills that gap. It runs quietly in the
background and pops up over anything when you hold **Back + Start**.

- **Home:** a Now Playing card that resumes, closes, or force-closes the app
  you were in (or controls background music when nothing is running), your
  pinned apps, a clock, and the battery level of every connected controller.
- **Windows:** every open window in one list. Switch to it, minimize it, ask
  it to close, or hold **Y** to force-close one that's frozen.
- **Discord:** Discord's web app inside the menu, with QR sign-in, an
  on-screen keyboard, pointer control, and voice that keeps running when the
  menu hides.
- **Watch:** a 4 × 2 grid for YouTube (TV layout), Netflix, Twitch, Plex,
  Spotify, Dropout, Crunchyroll, and Hulu—opening in Mouse mode automatically—
  plus a Cast to PC bar for YouTube TV codes, Spotify Devices, and Android.
- **Phone remote:** scan a QR code (or type the LAN address + 4-digit PIN) to
  use your phone as a **Trackpad**, **Keyboard**, or **Remote** over your
  local network.
- **Mouse mode & on-screen keyboard:** drive any Windows app with the stick
  or the Steam Controller's trackpads (with haptics), and type without
  stealing focus.
- **Dock:** volume ring, sound output switcher (TV, speakers, headset), main
  display / Win+P / HDR switcher, phone remote, Bluetooth controller pairing,
  and Sleep, Restart, or Shut down (hold **A** to confirm).
- **Three themes:** **Frosted glass** (Smoked Obsidian with drifting ambient
  lights), **Classic**, and **Bold colour blocks**, applied across the menu,
  on-screen keyboard, and pop-ups.
- **Plays nice with Steam:** whenever Steam Big Picture is open, Steamed
  Potato steps aside. **Help > Steam setup** also includes a one-click switch
  (with backup & Undo) to stop Steam's Desktop Layout from fighting your right
  stick or Start button.
- **Always there:** starts with Windows, supports wake from sleep with a
  controller (with compatible hardware), warns on low controller battery,
  enters ambient mode when Home sits idle, and checks for signed updates from
  GitHub Releases.

## In action

| | |
| --- | --- |
| ![The Watch tab: 4x2 grid of streaming services and a centered Cast to PC bar](docs/images/demo-watch.webp) | ![Floating glass dock: Volume ring, sound output switcher, and Power popovers](docs/images/demo-dock.webp) |
| **Watch:** 4 × 2 streaming grid and Cast bar. | **Dock:** volume ring, sound output, and Power. |
| ![Live theme switching between Frosted glass, Classic, and Bold colour blocks](docs/images/demo-themes.webp) | ![Phone remote pairing card with QR code and 4-digit PIN over Smoked Obsidian glass](docs/images/phone.jpg) |
| **Themes:** Frosted glass, Classic, and Bold colour blocks. | **Phone remote:** Trackpad, Keyboard, and Remote over LAN. |
| ![The Windows tab: open windows list with switch, minimize, close and force-close actions](docs/images/windows.jpg) | ![Settings and help open on Steam setup](docs/images/settings-help.jpg) |
| **Windows:** switch, minimize, close, or force-close. | **Settings & Help:** Steam setup and diagnostics on the TV. |

## Requirements

- **Windows 10 or 11 (64-bit).**
- **A controller.** Tested with the Steam Controller (2026) and PlayStation
  DualSense; Xbox, Nintendo Switch Pro, and most USB/Bluetooth controllers are
  supported through [SDL3](https://www.libsdl.org/).
- **A TV or monitor.** Designed on a 1920 × 1080 logical stage that scales
  sharply to **4K TVs**, 1440p, and ultrawide displays.

## Install

1. Download `Steamed.Potato_<version>_x64-setup.exe` from the
   [latest release](https://github.com/georgechavez0016-boop/steam-potato/releases/latest).
2. Run it. If Windows shows **"Windows protected your PC"**, click
   **More info** and then **Run anyway**. That warning appears because the
   app isn't code-signed yet, not because anything is wrong with it
   ([why](docs/setup-guide.md#windows-protected-your-pc)).
3. No admin rights needed. Launch Steamed Potato from the Start menu (or let
   the installer open it) to walk through the one-minute first-run setup.

From then on it starts with Windows. **Hold Back + Start** on your controller
to open or hide the menu from anywhere, even over a game.

The [setup guide](docs/setup-guide.md) covers the rest: Steam settings that
avoid clashes, waking the PC from the sofa, Discord, updating, and
uninstalling.

## The buttons

| Button | What it does |
| --- | --- |
| Hold **Back + Start** | Open or hide the menu from anywhere (configurable) |
| Tap **Start** | Options for what you're on, plus Settings and Help |
| **D-pad** or **left stick** | Move focus |
| **A** / **B** | Open / go back |
| **LB** / **RB** | Switch between Home, Windows, Discord, and Watch |
| Hold **Y** | Force-close the game or window you're on |
| **LT** / **RT** / **RS** | Previous track / next track / play-pause (when Home has no overlay open) |

On-screen button hints automatically match your controller: PlayStation pads
show shapes and L1/R1, Switch pads show their own letters.

## Documentation

- [Setup guide](docs/setup-guide.md): installing, first run, Steam settings,
  wake from sleep, Discord, updates, uninstalling, and troubleshooting.
- [v1 spec](docs/spec.md) and [roadmap](docs/roadmap.md): design and milestones.
- [Releasing](docs/releasing.md) and [auto updates](docs/updates.md): for
  maintainers.

## Building from source

You need Rust (stable) and the
[Tauri 2 prerequisites for Windows](https://v2.tauri.app/start/prerequisites/).

```powershell
cd src-tauri
cargo tauri build
```

The installer lands in `src-tauri/target/release/bundle/nsis/`.

## Not affiliated

Steamed Potato is an independent, open-source project. It is not made by,
endorsed by, or affiliated with Valve Corporation, Discord Inc., Microsoft,
Sony, or Nintendo. Steam, Steam Big Picture, and Steam Controller are
trademarks of Valve Corporation; Discord is a trademark of Discord Inc.;
Xbox and Windows are trademarks of Microsoft; PlayStation and DualSense are
trademarks of Sony Interactive Entertainment; Nintendo Switch is a trademark
of Nintendo. Other names belong to their owners and are used only to say what
the app works with.

## Licence

[MIT](LICENSE)
