# Steamed Potato

A gamepad-first menu for Windows PCs on living-room TVs.

Sit down, turn on the PC, and do the everyday things with a controller:
open apps, switch and close windows, force-close a frozen game, move the
mouse, type with an on-screen keyboard, change the volume and sound output,
pair Bluetooth controllers, sleep or shut down, use Discord, and open
streaming apps. It steps aside whenever Steam Big Picture is open.

**Status:** early development, not ready to use yet.

Formerly called Steam Potato. The first start under the new name moves the
old settings and log folders (`%APPDATA%\SteamPotato`, `%LOCALAPPDATA%\SteamPotato`)
to `SteamedPotato` and removes the old-named Run entry (and any old sign-in task).

## Planned for v1

- Opens at startup; hold **Back + Start** to show or hide the menu (configurable).
- Works with Xbox, PlayStation, Switch, generic and Steam Controller (2026) pads, including the Steam Controller's trackpads, through SDL3.
- Home: Now Playing card, pinned apps (Big Picture, browser, File Explorer), controller battery levels.
- Windows tab, mouse mode, on-screen keyboard, power menu, volume and sound output, Bluetooth pairing.
- Discord tab, Watch tab (streaming apps, YouTube TV layout), cast to PC, ambient mode, low-battery pop-ups.

## Building

Rust (stable) and the Tauri 2 prerequisites for Windows are needed.

```
cd src-tauri
cargo tauri build
```

## Licence

MIT
