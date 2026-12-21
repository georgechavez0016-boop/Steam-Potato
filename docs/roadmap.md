# Steamed Potato roadmap and v1 plan

> Copied on 2026-12-19 from the [roadmap Claude Doc](https://claude.ai/artifact/56hR15gRmfDQAFWGXPcunu). The roadmap was proposed and is still awaiting George's sign-off. Anything marked **(guess)** is an estimate, not a decision. Notes marked **[repo note]** were added in this copy and are not in the original.
>
> Tracking: each milestone below is a [GitHub Milestone](https://github.com/georgechavez0016-boop/steam-potato/milestones) and each done criterion is an issue in it.

## Summary

Steamed Potato v1 ships in six milestones, M0 to M5, with a public GitHub release around May 2027 (guess). The first milestone is a week of spikes that settle the four open technical questions before any feature work depends on them.

**North star:** sit down, power on the PC, and control the key media and PC functions with a gamepad alone.

**How to read this plan**

- The [v1 spec](spec.md) says *what* v1 does. This doc says *in what order*, *when it counts as done*, and *what could go wrong*.
- Anything marked **(guess)** is an estimate, not something George decided. Durations assume about 8 hours of build time a week (guess); halve or double them if that's off.
- Update it at the end of each milestone, not every week. Tick the done criteria, move the Now/Next/Later line, and re-check the risk list.

## Now / Next / Later

Now is de-risking and the first usable menu; Next is the rest of v1's features; Later is shipping v1 and then the backlog.

```
NOW                         NEXT                                LATER
M0 Ground truth  ─┐         M2 Drive Windows                    M5 Ship
M1 Couch basics  ─┘ ──gate──▶ M3 Living-room ready  ──gate──▶   Post-v1 backlog
                            M4 Media and extras
        gate 1: the menu works on George's TV
        gate 2: v1 scope is frozen
```

**[repo note]** The original doc shows this as a diagram; the text version above is redrawn from the gate sentence below.

Work doesn't cross a gate until its condition is met: Next starts only once the menu works on George's TV, and shipping starts only once v1 scope is frozen. Inside Now, M1 waits for M0's answers.

## v1 milestones

Each milestone ends with something George can use on the TV, so progress is felt, not just coded. A milestone is done only when every box under it is ticked on George's living-room PC, not a dev machine.

| Milestone | Goal | Size (guess) | Target (guess) |
|---|---|---|---|
| M0 Ground truth | Answer the open technical questions | 1 week | early Jan 2027 |
| M1 Couch basics | Summon the menu and launch apps from the couch | 3 weeks | late Jan |
| M2 Drive Windows | Handle any window, cursor and text box | 3 weeks | late Feb |
| M3 Living-room ready | Power, sound, pairing and Big Picture behave | 3 weeks | late Mar |
| M4 Media and extras | Discord, Watch tab and the 19 Dec additions | 4 weeks | late Apr |
| M5 Ship | Installer, two-week couch test, public release | 3 to 4 weeks | May 2027 |

### M0 Ground truth

Small throwaway tests, no product code. Each one either clears a risk or triggers its fallback (see Risks).

- [x] George connects GitHub and says go; the private repo exists with GitHub Issues and one GitHub Milestone per M below. **[repo note]** Done 19 Dec.
- [ ] Steam Controller trackpad test run with Steam closed and with Steam open; result written into the spec. **[repo note]** Trackpads, clicks and haptics passed on George's PC on 19 Dec; the Steam-closed vs Steam-open comparison is still to confirm.
- [ ] Wake test: PC sleeps, controller Home button wakes it, on George's PC (USB dongle and built-in Bluetooth both tried).
- [ ] Discord web app signs in by QR and holds a voice call inside a Tauri webview for 10 minutes.
- [ ] A bare Tauri window, hidden, measured in Task Manager for 10 minutes: under 60 MB and 1% CPU, or the close-when-hidden fallback is chosen.
- [ ] Back + Start held over one full-screen game brings a window to the front within 1 s.

### M1 Couch basics

Spec build step 1: shell, controller input, the combo, Home with real icons.

- [ ] Starts with Windows; Home is on screen within 5 s of sign-in.
- [ ] Hold Back + Start toggles the menu over a full-screen game in under 1 s, from any connected pad.
- [ ] Xbox, PlayStation, Switch and Steam Controller each move focus and press A, with Steam closed and open; no pad shows twice.
- [ ] Status capsules show player number and battery for each pad; wired pads show no ring.
- [ ] Big Picture, browser and File Explorer tiles show real icons and launch; Pin an app adds a Start menu app.
- [ ] No-controller state tells you how to connect one.

### M2 Drive Windows

Spec build step 2.

- [ ] Windows tab lists open windows; switch, minimize, close and hold-Y force close all work, including over a focused game.
- [ ] Now Playing card shows the app in front; Close asks it to quit; holding Y for 2 s ends a frozen test app.
- [ ] Mouse mode: stick or right trackpad moves the cursor, A clicks, B right-clicks, scrolling works in a browser and File Explorer.
- [ ] On-screen keyboard types a web address into the browser without taking focus.

### M3 Living-room ready

Spec build step 3.

- [ ] Power circle: Sleep works; Restart and Shut down need hold A, and a tap does nothing.
- [ ] Volume circle changes level and shows it as a ring.
- [ ] Pair screen pairs, disconnects and forgets a Bluetooth pad using another pad, no keyboard touched.
- [ ] Low-battery pop-up appears below 20% over a game for 4 s; not shown for a Steam Controller while Big Picture is open.
- [ ] Opening Big Picture hides the menu with a 4 s toast, across 20 open and close cycles with zero overlaps.

### M4 Media and extras

Spec build step 4. If time runs short, cut from the bottom of this list into v1.1 (see the cut line under Risks).

- [ ] Discord tab: QR sign-in, point and click, mute, deafen, type; voice keeps running when the menu hides.
- [ ] Watch tab: each tile opens the service's app or full-screen site; YouTube opens its TV layout.
- [ ] Sound output circle lists outputs and switches between TV and headset.
- [ ] Cast to PC card: YouTube TV code and Spotify device both work from George's phone.
- [ ] Ambient mode starts after 10 idle minutes on Home, never during a game or video, and any button returns.
- [ ] Wake from controller: the check screen gives the right answer on George's PC.
- [ ] **[repo note]** Trackpad haptics: tick on pointer move, click on pad press and focus move, works with Steam closed, can be turned off in config. The spec lists this under "Also in v1" but the roadmap has no milestone for it; placed in M4 (guess).

### M5 Ship

Spec build step 5.

- [ ] A tagged release builds the installer and portable .exe on GitHub Actions.
- [ ] Installer runs on a clean Windows 10 or 11 machine or VM with no other downloads.
- [ ] Two-week couch test passes: 10 everyday tasks done with a controller alone, first try; no mouse or keyboard needed for 14 days.
- [ ] Footprint and speed checks from the spec pass on George's PC.
- [ ] README with setup, supported pads and known limits; MIT licence; repo made public.

## Risks

The two biggest unknowns, trackpads and wake, can't sink v1: each has a fallback that keeps the rest of the plan intact. The biggest real threat is time, since v1 is a lot for one part-time builder.

| Risk | Odds | Impact if it hits | Fallback | Checked in |
|---|---|---|---|---|
| Steam Controller trackpads don't come through on Windows. **[repo note]** Largely cleared: both pads work on George's PC (19 Dec); Steam-closed check pending | Low (was Medium) | Trackpad pointer, scrolling and keyboard pointing lose the Steam Controller | Stick drives the pointer for all pads; try OpenPuck trackpad modes; revisit when SDL updates | M0 |
| Controller can't wake the PC from sleep (test pending) | High | Wake feature works on few PCs | Ship it as "where supported" with the check screen and a USB dongle tip; else move to v1.1 | M0 |
| Time: solo, part-time, a large v1 (guess) | High | v1 slips past spring | Cut line below; one milestone at a time; no new v1 scope without something coming out | Every milestone |
| Discord web app blocks sign-in or voice inside an embedded webview | Medium (guess) | Discord tab can't hold calls | Discord tile opens the Discord desktop app instead | M0 |
| Hidden memory goes over 60 MB with a webview | Medium | Misses the footprint goal | Close the menu window when hidden, reopen on the combo | M0, M5 |
| Windows won't let the menu jump in front of a full-screen game (focus rules) (guess) | Medium | Combo feels broken in some games | Borderless-window tip in README; a small always-on-top toast first; test a few games early | M0, M1 |
| Sound output uses an undocumented Windows call | Medium | A Windows update could break it | Fall back to opening Windows sound settings | M4 |
| On-screen keyboard and mouse can't reach admin windows or UAC prompts (Windows blocks it) (guess) | High | Some installers and prompts need a real mouse | Document it; optional "run as admin" setting later | M2 |
| Back + Start quits emulators set up by EmuDeck or RetroDECK | Known | Accidental emulator quit | Accepted by George; combo is changeable in the config file | Done |
| ~~GitHub not connected yet~~ **[repo note]** Resolved 19 Dec | — | — | — | Done |

### Cut line

If M4 runs long, move items to v1.1 in this order, top first: ambient mode, cast to PC, sound output, wake from controller. The Discord tab and Watch tab stay in v1 because they serve the north star most directly (guess: George can reorder this).

## Post-v1 backlog

Nothing here starts until v1 is public and George has used it daily for a few weeks. The order below is a suggestion (guess), ranked by value to the couch player against effort; re-rank it after the couch test.

| Rank | Item | What it is | Size (guess) | Depends on or risks |
|---|---|---|---|---|
| 1 | Phone as keyboard | Scan a QR code on the TV and type on your phone | Small | A tiny local web server; same-network only |
| 2 | Performance chip | FPS, temperature and GPU load in a small capsule | Small to medium | Reading FPS needs a game hook or a tool like PresentMon; temps and GPU load are easier |
| 3 | Profiles | Pick who's playing at startup; own pins, Discord account and look | Medium | Settings must move out of one config file; Discord needs one webview session per profile |
| 4 | Unified game launcher | Steam, Xbox, Epic and GOG games in one row, by last played | Large | Each launcher stores its library differently; artwork sources |
| 5 | Quick shelf overlay | Slim mid-game overlay for battery, volume, time and Discord voice | Large | May clash with the Steam overlay and anti-cheat; prototype alongside Steam first |

**v1.1 candidates from the spec** (P1, smaller than the backlog above): settings screen, automatic updates, Lock in the Power menu, music controls on Watch, and iPhone casting. Anything cut from M4 lands here first.

## Working rhythm

One milestone at a time, in two-week cycles, with about 15 minutes of planning per cycle. That's all the process a solo part-time project needs.

- **Cycle:** two weeks, one goal sentence, taken from the current milestone's done criteria.
- **Capacity:** plan for about 12 of the 16 hours in a cycle (75%, guess), so the plan survives a busy week.
- **Tracking:** GitHub Issues, one per done criterion, grouped by a GitHub Milestone per M. Labels: `bug`, `spike`, `cut-candidate`. **[repo note]** Also added: `backlog`, `v1.1`, `risk`, and `area:*` labels (guess).
- **End of cycle:** tick what passed on the TV, move unfinished items honestly, and skim the risk table.
- **End of milestone:** update this doc's Now/Next/Later and targets.
- **New ideas:** go straight to the backlog, never into the current milestone.

### First cycle: M0 Ground truth

**Goal:** by the end of the cycle, every open question in the spec has an answer or a chosen fallback.

| Priority | Item | Hours (guess) | Needs |
|---|---|---|---|
| P0 | ~~Connect GitHub, create the repo, Issues and Milestones~~ **[repo note]** Done 19 Dec | 1 | George at his PC |
| P0 | Steam Controller trackpad test, Steam closed and open | 1 | Test zip already in the project files |
| P0 | Wake-from-controller test | 2 | BIOS USB wake setting |
| P0 | Discord in a Tauri webview: QR sign-in and 10-minute call | 3 | Bare Tauri app |
| P1 | Hidden-window memory and CPU measurement | 2 | Same bare Tauri app |
| P1 | Combo over a full-screen game | 2 | One installed full-screen game |
| | **Total** | **11 of about 12** | |
