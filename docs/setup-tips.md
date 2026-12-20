# Setup tips

## Waking the PC with a controller

Steamed Potato can wake a sleeping PC when you press the controller's Home
button, but whether that works depends on how the controller connects:

- **USB receiver or dongle (works best).** Tested on George's PC with the
  Steam Controller's USB dongle: pressing Home wakes the PC. If it doesn't
  on yours:
  1. Device Manager > the receiver (under *Universal Serial Bus devices* or
     *Human Interface Devices*) > Properties > Power Management: tick
     **Allow this device to wake the computer**.
  2. In the BIOS/UEFI, turn on **USB wake** (sometimes "Wake on USB" or
     "USB power in S3/S4") and turn **ErP** off, so USB ports keep power
     while the PC sleeps.
- **Bluetooth (depends on the adapter).** Many Bluetooth adapters switch off
  when the PC sleeps and can't wake it. If the wake options for the
  Bluetooth adapter in Device Manager are greyed out or missing, that adapter
  can't do it; an updated driver from the adapter maker sometimes adds it,
  otherwise use a USB receiver or a different adapter. (George's current
  Bluetooth adapter can't wake his PC.)

The **"Can my controller wake this PC?"** button on the Pair screen tells you which devices on your PC are
allowed to wake it.

## Discord voice stuck on "DTLS Connecting"

If joining a voice channel in the Discord tab hangs at **DTLS Connecting**
(and it does the same in a normal browser), the PC's network is the cause,
not Steamed Potato. On George's PC, **flushing the DNS cache** fixed it: open
Command Prompt and run `ipconfig /flushdns`, then rejoin the call. If that
doesn't help, try with any VPN turned off.

## "Action Set Activated: Gamepad" pop-ups from Steam

With Steam running and no game or Big Picture open, Steam applies its
**Desktop Layout** to the controller. In that layout a long press of Start
switches between two action sets, "Desktop" and "Gamepad", and Steam shows an
**Action Set Activated** pop-up each time. Holding Back + Start to open or hide
Steamed Potato is also a long press of Start, so it flips the set too, and the
controller can be left in "Gamepad" on the desktop.

It's harmless, and Steamed Potato still reads the controller normally. To stop it:
Steam > Settings > Controller > **Desktop Layout** > Edit, find the Start
button's long-press action ("Change action set" or similar), and remove it.
Or change Steamed Potato's combo in `%APPDATA%\SteamedPotato\config.json` to
buttons without a long-press action.

## Right stick moves the mouse instead of scrolling

In Mouse mode, Steamed Potato scrolls with the right stick (up/down, and
left/right for rows of shows). If the pointer moves as well, that's Steam: with
Steam running, its **Desktop Layout** for the Steam Controller can map the right
stick to the mouse in any non-Steam window. Steam > Settings > Controller >
**Desktop Layout** > Edit, and set the right joystick to **None** (or to a scroll
wheel). The trackpads keep working.
