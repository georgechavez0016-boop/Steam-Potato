# Steamed Potato v1 spec

> Copied on 2026-12-19 from the [v1 spec Claude Doc](https://claude.ai/artifact/5aCsPwH1ebJt8taB7KhdDu). Notes marked **[repo note]** were added in this copy and are not in the original.

## Problem and goals

Steamed Potato v1 lets someone on the couch run a Windows gaming PC on a TV with only a gamepad: launch apps, switch windows, chat on Discord, pair controllers and power down, without reaching for a mouse or keyboard. Today Steam Big Picture covers games well, but anything outside Steam (a browser, File Explorer, Discord, a frozen game, Windows' own power and Bluetooth menus) still needs a mouse and keyboard.

It is built for George's living-room PC first, then released free on GitHub for anyone with a TV-connected Windows gaming PC.

**Goals**

1. Every v1 task (launch, switch, close, type, pair, sleep) is done with a controller alone, with no mouse or keyboard at any step, setup included.
2. Opening the menu from anywhere takes under 1 second from the button combo.
3. It stays out of the way: under 1% CPU and under 100 MB memory while hidden (Discord, when open, adds its own web app's memory), and it never draws over Steam Big Picture.
4. Works with Xbox, PlayStation, Switch, generic and Steam Controller (2026) pads, with or without Steam running.
5. A new user understands each widget from its shape and place on screen, without a tutorial.

**Non-goals for v1**

- **Replacing Steam Big Picture.** It already handles games and the Steam store; Steamed Potato steps aside when it opens.
- **A game library or store.** Pinned apps and Steam's own artwork only; no scanning of other launchers.
- **A live Discord voice widget** (who's talking, in-app mute state). It needs Discord's local connection, which only approved developers get; v1 embeds Discord's web app instead.
- **Remapping controller buttons inside games.** Steam Input already does this.
- **macOS, Linux, or Windows on ARM.** Windows 10 and 11, 64-bit only.
- **A settings screen.** Settings live in a config file in v1.

## User stories

**Couch player (the main user)**

- As a couch player, I want to open the menu from any game or app with one button combo, so that I never need to get up for the mouse.
- As a couch player, I want to see what's running and resume, close or force close it, so that a frozen game doesn't trap me.
- As a couch player, I want to launch my pinned apps by their real icons, so that I find them at a glance.
- As a couch player, I want to switch between or close open windows, so that I can get back to a browser or chat.
- As a couch player, I want to type with an on-screen keyboard into whatever app is in front, so that I can search or enter a web address.
- As a couch player, I want to use the controller as a mouse (stick or Steam Controller trackpad), so that apps without controller support still work.
- As a couch player, I want to read and reply on Discord, and mute or deafen myself, without leaving the couch.
- As a couch player, I want to see each controller's battery and get a warning when one runs low, so that it doesn't die mid-game.
- As a couch player, I want to put the PC to sleep, restart or shut down from the controller, so that I don't need the power button.
- As a couch player, I want the menu to step aside when Steam Big Picture opens, so that the two never fight over the screen.

**Setting up**

- As a new user, I want to pair a Bluetooth controller using a controller I already have connected, so that setup needs no keyboard.
- As a new user, I want the PC to boot straight into the menu, so that it feels like a console.

**Edge cases**

- As a couch player with no controller connected, I want the menu to say so and how to connect one, instead of showing nothing.
- As a couch player who pressed Restart by mistake, I want a hold-to-confirm step, so that a stray press does nothing.

## Requirements

### Must have (P0)

| Area | Requirement | Acceptance criteria |
|---|---|---|
| Startup | Starts with Windows and opens full screen into Home | After sign-in, Home is on screen within 5 s; if Big Picture launches at boot, Big Picture stays in front |
| Summon | Hold Back + Start (0.5 s) on any controller toggles the menu | Works over any game or app, including full-screen games; menu appears within 1 s; the combo can be changed in the config file. Known clash: emulators set up by EmuDeck or RetroDECK quit on Back + Start (accepted by George) |
| Controllers | Reads Xbox, PlayStation, Switch Pro and Joy-Con, generic and Steam Controller (2026) pads | Each type drives the menu with Steam closed and with Steam open; a pad Steam has taken over is not shown twice |
| Controllers | Status capsules show each pad's player number and battery | Battery ring and percent match the pad's report; charging shows a bolt; wired pads show no ring |
| Low battery | Pop-up when a pad drops below 20% | Shows over games and Big Picture for 4 s; not shown for a Steam Controller while Big Picture is open |
| Now Playing | Wide card shows the app in front with Resume, Close, hold-Y force close | Close asks the app to quit (it can still ask to save); holding Y for 2 s ends a frozen process |
| Apps | Square tiles launch pinned apps; Big Picture, Browser, File Explorer pinned by default | Each tile shows the app's real icon; launching hides the menu; Pin an app picks from Start menu apps; X on a tile unpins it |
| Windows | Lists open windows; switch, minimize, close, hold-Y force close | The chosen window comes to the front even if a game was focused |
| Discord | Discord tab embeds Discord's web app | QR sign-in works with the controller; trackpad or stick points and clicks; quick controls mute, deafen, jump to channel, type; voice keeps running when the menu hides |
| Mouse mode | Stick or right trackpad moves the cursor; A click, B right click, left trackpad or right stick scrolls | Works in any desktop app; the combo leaves mouse mode |
| Keyboard | On-screen keyboard types into the app in front without taking focus | Letters, numbers, shift, backspace, space, enter; right trackpad can point at keys |
| Dock | Circles for Mouse, Keyboard, Volume, Pair, Power | Volume shows a ring for level; Power expands into Sleep, Restart, Shut down; Restart and Shut down need hold A |
| Bluetooth | Pair screen lists nearby and paired controllers | Pair, disconnect and forget work using a controller that is already connected |
| Big Picture | Menu steps aside while Big Picture is open | Nothing is drawn over Big Picture; a 4 s toast explains; the combo still brings the menu back |
| Install | Single installer from GitHub Releases | No other downloads needed on a clean Windows 10 or 11 PC (WebView2 is bundled or already present) |

### Also in v1 (added 19 Dec)

| Feature | Requirement | Acceptance criteria | Feasibility risk |
|---|---|---|---|
| Watch tab | Replaces Media. Square tiles for YouTube, Netflix, Twitch, Plex, Spotify, plus Add a service | Each tile opens the service's own Windows app if installed, else the website in a full-screen Edge app window with Mouse mode turned on (George's choice, 20 Dec); YouTube opens its TV layout, which already works with a controller | Low. Not embedded in our window: DRM video plays reliably only in the real app or browser |
| Cast to PC | Wide card on Watch shows how to send video from a phone | YouTube links with a TV code; Spotify lists the PC as a device; Android phones can cast their screen via Windows Wireless Display | Medium. iPhone screen mirroring (AirPlay) isn't built into Windows and is out of v1 |
| Sound output | New dock circle shows the current output and expands to a list (TV speakers, headset, soundbar) | A picks the output; no automatic switching | Medium. Windows has no public API for this; the common workaround (used by apps like EarTrumpet) is undocumented |
| Wake from controller | Press the controller's Home button to wake the PC from sleep | Works where the hardware allows; Steamed Potato turns on wake for the controller's USB receiver and shows a check screen saying whether this PC supports it | High. Built-in Bluetooth usually can't wake a sleeping PC ([Microsoft Q&A](https://learn.microsoft.com/en-us/answers/questions/4030464/allow-xbox-controller-integrated-bluetooth-to-wake)); a USB dongle with USB wake enabled in the BIOS works on many boards. Turning the TV on needs an HDMI-CEC adapter such as [Pulse-Eight's](https://support.pulse-eight.com/support/solutions/articles/30000053002-what-is-the-pulse-eight-cec-adapter-and-libcec-), since most PC graphics cards don't send CEC |
| Display controls (added 20 Dec, issue #52) | A Display circle in the dock: pick the main screen, turn HDR on or off per screen, and the Win+P modes (extend, duplicate, one screen only) | A layout change asks "Keep this?" and goes back by itself after 15 s without an answer; HDR changes take effect on the screen | Low. Main-screen switching confirmed on George's PC |
| Ambient mode | After 10 idle minutes on Home, show game art, a large clock and controller batteries | Any button returns to Home; never shown during a game or video; Windows' own sleep timer still applies | Low |
| Trackpad haptics | Steam Controller trackpads click and tick under your thumb when used in Steamed Potato, as they do in Steam | A light tick as the pointer moves, a firmer click on a trackpad press and when focus moves between widgets; works with Steam closed; can be turned off in the config file | Medium. SDL turns off the controller's own haptics and offers only rumble, so Steamed Potato sends Valve's haptic commands itself. **[repo note]** Tested on George's PC on 19 Dec: output reports 0x81 (pulse) and 0x82 (tick/click) are felt on both pads; feature reports 0xEA/0x8F are not |

Mockups: [Watch tab](https://claude.ai/artifact/PcdPQieJToE3zpZV6R2j8B#artboard-Watch), [sound output](https://claude.ai/artifact/PcdPQieJToE3zpZV6R2j8B#artboard-AudioMenu), [ambient mode](https://claude.ai/artifact/PcdPQieJToE3zpZV6R2j8B#artboard-Ambient).

### Nice to have (P1)

- Music controls on Watch: now-playing track with play, pause, next, previous.
- Lock option in the Power menu.
- iPhone screen casting (AirPlay receiver).
- Settings screen for pins, the combo and the low-battery level.
- Automatic updates from GitHub Releases.

### Later (P2), design for it now

- A live Discord voice widget, if Discord grants access once the app is public.
- Pinning non-Steam game launchers with their artwork.
- Translations: keep all on-screen words in one strings file.

## Design and technical approach

The look is set by the [TV menu mockup](https://claude.ai/artifact/PcdPQieJToE3zpZV6R2j8B) and its design review. Each widget kind has one shape and one place: capsules top right for status, a wide card top left for what's live, squares for apps, circles in the bottom dock for actions, text tabs for places. Text is 22 px or larger at 1080p, and the amber focus ring looks the same on every widget.

| Part | Built with | Job |
|---|---|---|
| App shell | Rust + Tauri 2 | Tray app, autostart, full-screen menu window |
| Controller input | SDL3 (3.4.22 or later), read in Rust | All pad types, Steam Controller trackpads and battery, works when the menu isn't focused |
| Windows actions | Rust `windows` crate | Launch, list, focus and close windows; force close; volume; sleep, restart, shut down; mouse and keyboard input |
| Big Picture watch | Rust, window events | Detects Big Picture opening and closing |
| Bluetooth | WinRT device pairing API | Find, pair, disconnect and forget controllers |
| Menu UI | Plain HTML, CSS and JS in Tauri's webview | Home, Windows, Discord, Watch screens; no web framework |
| Discord | Second webview loading Discord's web app | Kept alive while signed in so voice continues |
| Keyboard | Separate always-on-top window that never takes focus | Sends keystrokes to the app in front |

**Icons.** Pinned apps show their real icon, read from the app's .exe or Start menu shortcut at 256 px through the Windows shell; Store apps use their package logo. The tile tint is the icon's main colour, darkened so white text stays readable. Steam games use the artwork in Steam's local library cache. No company logos ship inside Steamed Potato: every icon comes from the app already installed. If no icon is found, the tile shows the app's first letter.

**Packaging.** GitHub Actions builds a Windows installer and a portable .exe on each tagged release, posted to GitHub Releases. The repo stays private until v1 is done, then goes public under the MIT licence.

## Success measures

v1 is done when George uses it for two weeks on his living-room PC without needing a mouse or keyboard, and every P0 acceptance check above passes.

- **Couch test:** 10 everyday tasks (launch browser, search a video, reply on Discord, pair a pad, sleep the PC…) each done with a controller alone, first try.
- **Speed:** menu on screen under 1 s after the combo; Home ready under 5 s after Windows sign-in.
- **Footprint:** under 1% CPU and under 100 MB memory while hidden, measured in Task Manager over 10 minutes. (George raised the limit from 60 MB on 20 Dec.)
- **Coexistence:** zero times the menu covers Big Picture across a week of use.
- **After public release:** GitHub stars, downloads per release and open bug count, checked monthly.

## Open questions

- [x] **Do Steam Controller trackpads come through on Windows?** Yes. On 19 Dec both trackpads reported touch, movement, pressure and clicks on George's PC (SDL 3.4.22). Confirmed with Steam fully closed on 20 Dec.
- [x] **Menu combo:** settled as hold Back + Start, changeable in the config file.
- [x] **GitHub access:** Done on 19 Dec: the private repo georgechavez0016-boop/steam-potato holds the code.
- [x] **Does Discord's web app allow sign-in and voice inside an embedded Edge webview?** Yes. On 20 Dec a call held steady for about 40 minutes, and mic and headset worked (after a DNS flush on George's network).
- [x] **Can the hidden-memory target hold with a webview?** Yes, with the limit set at 100 MB: Task Manager showed 30 to 38 MB with the menu hidden on 20 Dec.

## Build order

1. Shell, controller input, the combo and Home with real app icons.
2. Windows tab, Now Playing, force close, mouse mode and the on-screen keyboard.
3. Power menu, volume, Bluetooth pairing, low-battery pop-ups, Big Picture step-aside.
4. Discord tab, Watch tab and cast to PC, sound output, ambient mode, wake from controller.
5. Installer, GitHub Releases, two-week couch test, then public release.

## After v1 (backlog)

These wait until v1 is solid and George has used it daily.

- **Profiles:** pick who's playing at startup; each person gets their own pins, Discord account and look.
- **Game launcher:** Steam, Xbox, Epic and GOG games in one row, sorted by last played.
- **Quick shelf:** a slim mid-game overlay for battery, volume, time and Discord voice. Risk: it may clash with the Steam overlay, so test alongside it first.
- **Phone as keyboard:** scan a QR code and type on your phone.
- **Performance chip:** FPS, temperature and GPU load in a small capsule.
