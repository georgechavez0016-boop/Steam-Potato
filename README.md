<p align="center">
  <img src="ui/logo.svg" width="120" alt="Steamed Potato logo: a baked potato shaped like a gamepad">
</p>

<h1 align="center">Steamed Potato</h1>

<p align="center">
  A gamepad-first menu for Windows PCs on living-room TVs.<br>
  Sit down, turn on the PC, and run it from the sofa with just a controller.
</p>

<p align="center">
  <a href="https://github.com/georgechavez0016-boop/steam-potato/releases/latest"><b>Download</b></a> ·
  <a href="docs/setup-guide.md"><b>Setup guide</b></a> ·
  <a href="docs/setup-guide.md#troubleshooting"><b>Troubleshooting</b></a> ·
  <a href="https://github.com/georgechavez0016-boop/steam-potato/issues"><b>Report a bug</b></a>
</p>

![Steamed Potato's Home screen on a TV: a Now Playing card with Resume, Close and hold-Y force close, a row of pinned app tiles, a clock, controller battery chips, and a dock with Mouse, Keyboard, Volume, sound output, display, Pair and Power](docs/images/home.jpg)

> **Status:** pre-release. Things may change before the first public version.

## What it does

Windows is hard to use from the sofa. Steam Big Picture is great for games,
but the moment you need to close a frozen game, switch the sound to your
headset, find a browser window or shut the PC down, you're reaching for a
mouse. Steamed Potato fills that gap. It runs quietly in the background and
comes up over anything when you hold **Back + Start**.

- **Home:** a Now Playing card that resumes, closes or force-closes the game
  you were in, your pinned apps, a clock, and the battery level of every
  connected controller.
- **Windows:** every open window in one list. Switch to it, minimize it,
  ask it to close, or hold **Y** to force-close one that's frozen.
- **Discord:** Discord's web app inside the menu, with sign-in by QR code,
  an on-screen keyboard, and voice that keeps running when the menu hides.
- **Watch:** big tiles for YouTube (in its TV layout), Netflix, Twitch, Plex,
  Spotify and more, plus casting from your phone to the PC.
- **Mouse mode and keyboard:** drive any app with the stick or the Steam
  Controller's trackpads, and type with an on-screen keyboard.
- **Dock:** volume, sound output (speakers, headset, TV), main display and
  HDR, Bluetooth controller pairing, and Sleep, Restart or Shut down.
- **Plays nice with Steam:** whenever Steam Big Picture is open, Steamed
  Potato steps aside and leaves Big Picture in front.
- **Always there:** starts with Windows, can wake the PC from sleep with the
  controller (with the right hardware), warns you when a controller's battery
  runs low, and shows an ambient clock and art when Home sits idle.

## Screenshots

| | |
| --- | --- |
| ![The Windows tab: a list of open windows with the selected one's actions on the right](docs/images/windows.jpg) | ![The Watch tab: streaming service tiles and a "Cast to this PC" row](docs/images/watch.jpg) |
| **Windows:** switch, minimize, close or force-close. | **Watch:** streaming tiles and casting. |
| ![A tap of Start opens an options panel on the right with tile options, Settings, Help and Copy diagnostics](docs/images/options.jpg) | ![Settings and help, open on the Steam setup tips](docs/images/settings-help.jpg) |
| **Options:** tap Start on anything. | **Settings and help:** everything on the TV. |

## Requirements

- Windows 10 or 11, 64-bit.
- A controller. Tested with the Steam Controller (2026) and the PlayStation
  DualSense. Xbox, Switch Pro and most generic USB or Bluetooth pads are
  supported through [SDL3](https://www.libsdl.org/) as well.
- A TV or monitor. The menu is designed for 1920 × 1080 and scales to any
  16:9 screen.

## Install

1. Download `Steamed.Potato_<version>_x64-setup.exe` from the
   [latest release](https://github.com/georgechavez0016-boop/steam-potato/releases/latest).
2. Run it. If Windows shows **"Windows protected your PC"**, click
   **More info** and then **Run anyway**. That warning appears because the
   app isn't code-signed yet, not because anything is wrong with it
   ([why](docs/setup-guide.md#windows-protected-your-pc)).
3. The installer needs no admin rights. Open Steamed Potato from the Start
   menu (or let the installer start it), and it walks you through a
   one-minute setup.

From then on it starts with Windows. **Hold Back + Start** on your controller
to open or hide the menu from anywhere, even over a game.

The [setup guide](docs/setup-guide.md) covers the rest: Steam settings that
avoid clashes, waking the PC from the sofa, Discord, updating and uninstalling.

## The buttons

| Button | What it does |
| --- | --- |
| Hold **Back + Start** | Open or hide the menu, from anywhere (configurable) |
| Tap **Start** | Options for what you're on, plus Settings and Help |
| **D-pad** or **left stick** | Move |
| **A** / **B** | Open / go back |
| **LB** / **RB** | Switch between Home, Windows, Discord and Watch |
| Hold **Y** | Force-close the game or window you're on |

On-screen button hints follow your controller: a PlayStation pad sees its
shapes and L1/R1, a Switch pad its own letters.

## Documentation

- [Setup guide](docs/setup-guide.md): installing, first run, Steam settings,
  wake from sleep, Discord, updates, uninstalling and troubleshooting.
- [v1 spec](docs/spec.md) and [roadmap](docs/roadmap.md): what's planned.
- [Releasing](docs/releasing.md) and [auto updates](docs/updates.md): for
  maintainers.

## Building from source

You need Rust (stable) and the
[Tauri 2 prerequisites for Windows](https://v2.tauri.app/start/prerequisites/).

```
cd src-tauri
cargo tauri build
```

The installer lands in `src-tauri/target/release/bundle/nsis/`.

## Not affiliated

Steamed Potato is an independent, open-source project. It is not made by,
endorsed by or affiliated with Valve Corporation, Discord Inc., Microsoft,
Sony or Nintendo. Steam, Steam Big Picture and Steam Controller are
trademarks of Valve Corporation; Discord is a trademark of Discord Inc.;
Xbox and Windows are trademarks of Microsoft; PlayStation and DualSense are
trademarks of Sony Interactive Entertainment; Nintendo Switch is a trademark
of Nintendo. Other names belong to their owners and are used only to say what
the app works with.

## Licence

[MIT](LICENSE)
