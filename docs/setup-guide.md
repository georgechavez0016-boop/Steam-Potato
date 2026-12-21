# Setup guide

Everything you need to get Steamed Potato running on a living-room PC, and
what to do when something isn't right. Most of this is also on the TV:
tap **Start**, then **Help**.

- [Install](#install)
- [First run](#first-run)
- [Everyday use](#everyday-use)
- [Steam settings that avoid clashes](#steam-settings-that-avoid-clashes)
- [Controllers](#controllers)
- [Waking the PC from the sofa](#waking-the-pc-from-the-sofa)
- [Discord](#discord)
- [Watch and casting](#watch-and-casting)
- [Settings](#settings)
- [Updates](#updates)
- [Uninstall](#uninstall)
- [Troubleshooting](#troubleshooting)

## Install

1. Go to the [latest release](https://github.com/georgechavez0016-boop/steam-potato/releases/latest)
   and download `Steamed.Potato_<version>_x64-setup.exe`.
2. Run it. It installs for your Windows user only, so it needs no admin
   rights. It goes to `%LOCALAPPDATA%\Steamed Potato`, adds a Start menu
   shortcut and an entry in **Settings > Apps**, and installs Microsoft's
   WebView2 runtime if the PC doesn't already have it.
3. Start Steamed Potato from the Start menu if the installer didn't start it.

Needs Windows 10 or 11, 64-bit.

### "Windows protected your PC"

The first time you run the installer, Windows SmartScreen may show a blue
**Windows protected your PC** box naming an **unknown publisher**. Click
**More info**, then **Run anyway**.

This happens because the app isn't code-signed. A code-signing certificate
costs money every year, so Steamed Potato ships without one for now. The
source code is all here, and every release is built from it by GitHub
Actions ([how releases are made](releasing.md)), not on anyone's own PC.
Updates the app installs itself are checked against a signature of their
own before they run ([details](updates.md)).

### If your antivirus objects

Some antivirus tools are suspicious of new, unsigned apps that start with
Windows. Steamed Potato starts itself with an ordinary per-user **Run**
entry in the registry (the same thing **Settings > Apps > Startup** shows),
not a scheduled task or a service. If your antivirus quarantines it anyway,
restore it from the antivirus's quarantine and allow it, or download the
installer again from the release page.

## First run

The first time it opens, Steamed Potato walks you through five short steps
with the controller:

1. **Welcome**, with your controllers and their battery.
2. **The two buttons to remember:** hold **Back + Start** to open or hide the
   menu from anywhere, and tap **Start** for options. Try the combo there and
   the step ticks itself off.
3. **Steam fixes**, the same as in [the section below](#steam-settings-that-avoid-clashes).
4. **Mouse mode and the keyboard.**
5. **Your Home tiles:** pin a few suggested apps and choose whether to start
   with Windows (on by default).

![The second setup step: a controller drawing with Back and Start lit up, and the buttons to remember listed beside it](images/first-run.jpg)

Press **X** to skip setup at any point. To see it again: tap **Start** >
**Help** > **Welcome setup** > **Start setup**.

## Everyday use

| Button | What it does |
| --- | --- |
| Hold **Back + Start** | Open or hide the menu, from anywhere, even over a game |
| Tap **Start** | Options for what you're on, plus Settings, Help and Copy diagnostics |
| **D-pad** or **left stick** | Move |
| **A** / **B** | Open / go back (B on Home hides the menu) |
| **LB** / **RB** | Switch between Home, Windows, Discord and Watch |
| **Y** on a Home tile | Open it in Mouse mode, or not |
| **X** on a Home tile | Unpin it |
| Hold **Y** on Now Playing or a window | Force-close it, for when a game freezes |

**Home tiles.** The last tile, **Pin an app**, adds any installed app. Tap
**Start** on a tile to move it, unpin it, or set it to always open in Mouse
mode (it then shows a small pointer badge).

**Mouse mode.** For apps that don't understand a controller. The stick or a
Steam Controller trackpad moves the pointer, **A** clicks, **X** right-clicks,
the right stick scrolls, **Y** opens the on-screen keyboard and **B** returns
to the menu.

**Windows tab.** Every open window. **A** switches to it, **X** minimizes it,
a tap of **Y** asks it to close (so it can still offer to save) and holding
**Y** for two seconds force-closes it.

**Dock** (the round buttons along the bottom of Home): Mouse mode, keyboard,
volume, sound output, main display and HDR, Bluetooth pairing, and Power.
In Power, **Sleep** is one press; **Restart** and **Shut down** need **A**
held for a moment so they can't happen by accident.

**Steam Big Picture comes first.** While Big Picture is open and in front,
Steamed Potato stays out of the way, including when the PC wakes from sleep.
Close Big Picture or switch away from it to come back.

**Ambient mode.** When Home sits idle for 10 minutes (change it in Settings),
the screen switches to full-screen art and a clock. Any button brings Home
back.

## Steam settings that avoid clashes

When Steam is running but no game or Big Picture is open, Steam applies its
**Desktop Layout** to your controller. Two of its defaults get in the way.
Both are quick to change, and the first-run setup and **Help > Steam setup**
show the same steps.

![Settings and help on the TV, open on the Steam setup tips](images/settings-help.jpg)

### Let Steamed Potato make both changes

**Help > Steam setup > Fix Steam's Desktop Layout for me** makes both changes
below for every controller. Steam has to restart for it, so the first A press
only warns you and the second goes ahead: Steamed Potato closes Steam, saves
a backup of Steam's controller files, writes the fixed layout, starts Steam
again and checks that it's running and on screen. Turn the switch off to put
the backup back (Steam restarts again). Some older community layouts are stored in a
binary format the switch can't edit; change those by hand.

### Right stick moves the mouse in Mouse mode

In Mouse mode Steamed Potato scrolls with the right stick. If the pointer
moves as well, that's Steam's Desktop Layout mapping the right stick to the
mouse.

1. Steam > **Settings** > **Controller** > **Desktop Layout** > **Edit**.
2. **Joysticks** > **Right Joystick** > **Behavior**: pick **None** at the top
   of the list (or **Scroll Wheel**). The trackpads keep working.

### "Action Set Activated" pop-ups

In the Desktop Layout, a long press of **Start** switches between two
"action sets", and Steam shows an **Action Set Activated** pop-up each time.
Holding Back + Start to open the menu is also a long press of Start, so it
flips Steam's set too. It's harmless, and Steamed Potato still reads the
controller normally. To stop the pop-ups, either:

- Steam > **Settings** > **Controller** > **Desktop Layout** > **Edit**, find
  the Start button's long-press action ("Change action set" or similar) and
  remove it; or
- pick a combo without Start: tap **Start** > **Settings** > **Controller** >
  **Menu button combo** (for example **Back + right bumper** or
  **Click both sticks**).

## Controllers

Steamed Potato reads controllers through [SDL3](https://www.libsdl.org/),
with or without Steam running.

| Controller | Status |
| --- | --- |
| Steam Controller (2026), wired, dongle or Bluetooth | Tested. Both trackpads work as a pointer, with optional haptic clicks. |
| PlayStation DualSense | Tested. |
| Xbox controllers | Supported, not yet tested. |
| Nintendo Switch Pro and other Switch pads | Supported, not yet tested. Hints use Switch letters. |
| Generic USB and Bluetooth pads | Supported through SDL3's controller database. |

- **Battery.** Every connected controller appears in the top right of Home
  with its battery level (or "Wired"). A pop-up warns you when one drops
  below 20%, even in a game; change or turn it off in **Settings > Alerts**.
  For a Steam Controller while Big Picture is open, Steam shows its own
  warning instead.
- **Pairing a Bluetooth controller.** Press **Pair** in the dock, put the
  controller in pairing mode, and pick it from **Found nearby**.
- **Steam Controller clicks.** Small taps in the trackpads as you move
  around. Turn them off or change the strength in **Settings > Controller**.

## Waking the PC from the sofa

Steamed Potato can wake a sleeping PC when you press the controller's Home
button, but whether that works depends on how the controller connects and
on your PC's hardware. To see which devices may wake your PC: **Pair** in
the dock > **Can my controller wake this PC?**, or **Help > Wake from sleep**.

- **USB receiver or dongle (works best).** If pressing Home doesn't wake it:
  1. **Device Manager** > the receiver (under *Universal Serial Bus devices*
     or *Human Interface Devices*) > **Properties** > **Power Management**:
     tick **Allow this device to wake the computer**.
  2. In the PC's BIOS/UEFI, turn on **USB wake** (sometimes "Wake on USB" or
     "USB power in S3/S4") and turn **ErP** off, so the USB ports keep power
     while the PC sleeps.
- **Bluetooth (depends on the adapter).** Many Bluetooth adapters switch off
  when the PC sleeps and can't wake it. If the wake options for the
  Bluetooth adapter in Device Manager are greyed out or missing, that adapter
  can't do it. An updated driver from the adapter's maker sometimes adds it;
  otherwise use a USB receiver or a different adapter.

When the PC wakes, the menu comes up, unless Big Picture was in front, in
which case Big Picture stays.

## Discord

The **Discord** tab runs Discord's own web app inside the menu.

- **Signing in.** Pick **Log in with QR code** and scan the code with the
  Discord app on your phone. No typing needed. You stay signed in.
- **Quick controls** on the left: **Point and click** (right trackpad or
  stick), **Mute mic**, **Deafen**, **Jump to a channel** and
  **Type a message** with the on-screen keyboard.
- **Voice keeps running** when you hide the menu and go back to a game.
- Use a headset or mic that Windows already knows about; pick it under
  Discord's own **User Settings > Voice & Video**.

**Voice stuck on "DTLS Connecting".** If joining a voice channel hangs at
**DTLS Connecting**, and it does the same in a normal browser, the PC's
network is the cause, not Steamed Potato. Flushing the DNS cache often fixes
it: **Help > Discord voice > Flush DNS now** (or run `ipconfig /flushdns` in
Command Prompt), then rejoin the call. If that doesn't help, try with any VPN
turned off.

## Watch and casting

The **Watch** tab has big tiles for streaming services: YouTube, Netflix,
Twitch, Plex, Spotify and Dropout out of the box. A service opens in its
Windows app when you have it installed (Netflix, Plex, Spotify), otherwise
full screen in Microsoft Edge.

- **YouTube** opens in its TV layout inside Steamed Potato, made for a
  controller. **B** closes it and returns to the menu.
- Everything else opens straight into Mouse mode, since streaming sites
  need pointing and clicking. **B** or the menu combo brings the menu back.
- To change the tiles, edit the `services` list in the settings file (see
  [Settings](#settings)).

**Cast to this PC** (on the Watch tab):

- **YouTube:** opens YouTube's TV layout so you can link your phone with the
  TV code it shows.
- **Spotify:** opens Spotify; then pick this PC under **Devices** on your
  phone.
- **Android:** opens Windows' Wireless Display app (or the settings page that
  adds it) so you can cast your phone's screen.

## Settings

Tap **Start** > **Settings**. Changes save right away.

| Section | What's there |
| --- | --- |
| Controller | Menu button combo, hold time, pointer speed, Steam Controller clicks and their strength |
| Alerts | Low battery warning level, mode pop-ups |
| Home and startup | Ambient mode delay, Start with Windows |
| About and diagnostics | Version, update checks, Copy diagnostics |

Everything is stored in `%APPDATA%\SteamedPotato\config.json`, including
your pins and Watch tiles. If that file gets a mistake in it, Steamed Potato
starts with the defaults, says so in Settings, and keeps your file as
`config.broken.json` when it next saves.

## Updates

Steamed Potato checks this project's GitHub releases a little after it starts
and then every few hours. When there's a new version it asks next time you
open the menu: **A** to update now, **B** for later, or skip that version.
It installs with a small progress bar and the app restarts itself. Your
settings are kept.

Turn the checks off, or check now, in **Settings > About and diagnostics**.
You can always install a newer release over the top by hand.

## Uninstall

1. Windows **Settings** > **Apps** > **Installed apps** (Windows 10:
   **Apps & features**) > **Steamed Potato** > **Uninstall**.
2. To remove your settings, Discord sign-in and logs as well, tick
   **Delete the application data** on the uninstall page. Otherwise they're
   kept for next time in `%APPDATA%\SteamedPotato` and
   `%LOCALAPPDATA%\SteamedPotato`.

Uninstalling also removes the start-with-Windows entry. If you changed
Steam's Desktop Layout for Steamed Potato, you can change it back in Steam.

## Troubleshooting

**First: copy the diagnostics.** Tap **Start** > **Copy diagnostics** (or
**Settings > About and diagnostics > Copy diagnostics**). It copies the
versions, connected controllers, your settings and the latest log lines to
the clipboard, ready to paste into a
[bug report](https://github.com/georgechavez0016-boop/steam-potato/issues/new).
It includes app and window names but nothing you typed. The full log is at
`%LOCALAPPDATA%\SteamedPotato\steamed-potato.log`.

**Holding Back + Start does nothing.**
- Check the controller shows in the top right of Home (open Steamed Potato
  from the Start menu to see it). If it doesn't, reconnect it or pair it
  again.
- Make sure Steamed Potato is running: look for it in Task Manager. If it
  isn't starting with Windows, check **Settings > Home and startup > Start
  with Windows** and that it's switched on in Windows' **Settings > Apps >
  Startup**.
- While Big Picture is in front, Big Picture comes first. Close it, or
  switch away from it, and try again.
- Try a different combo in **Settings > Controller**.

**"Action Set Activated" pop-ups, or the right stick moves the mouse.**
See [Steam settings that avoid clashes](#steam-settings-that-avoid-clashes).

**A game is frozen.** Hold the combo to bring up the menu, then hold **Y**
on the Now Playing card (or on the game in the Windows tab) for two seconds.

**An app ignores the controller.** Open it in Mouse mode: **Y** on its tile,
or turn on Mouse mode in the dock.

**The PC won't wake from the controller.** See
[Waking the PC from the sofa](#waking-the-pc-from-the-sofa). Bluetooth
adapters often can't do it.

**Discord voice won't connect.** See [Discord](#discord).

**Text looks too big or small.** The menu is laid out for 1920 × 1080 and
scales to fill the screen, so Windows' display scaling doesn't affect it.
On ultrawide screens it keeps its shape with dark bars at the sides.

**Still stuck?** [Open an issue](https://github.com/georgechavez0016-boop/steam-potato/issues/new)
with what you did, what happened, and the copied diagnostics.
