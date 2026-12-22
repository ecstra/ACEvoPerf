---
name: BUG-006-the-graphics-card-hangs-when-the-game-leaves-fullscreen-at-a-lower-resolution
kind: bug
description: the game crashed with a reset of the graphics card 12 ms after it put the desktop's resolution back, seconds after a change to 1280x720
updated: 2026-12-22
links: [build-specs/BUILD-014-keep-the-texture-pool-through-a-graphics-change.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: stability
reported: 2026-12-22
---

## Problem

After a change from 1920x1080 borderless to 1280x720 the game ran for about five seconds, froze and crashed with a graphics card reset.

## Evidence

Seen once, on 2026-12-22 in 0.10.2 with the development build of e800de7, session `four-fixes-1-20261222`.

- 13:48:05 the owner changed the resolution, which the game runs in fullscreen by switching the monitor's resolution. The renderer was built again and drew 298 frames at about 95 fps.
- 13:48:10.498 the game's log says `[Monitor] restoring display mode`. The last frame finished on the graphics card 12 ms later, and nothing after it.
- 13:48:28 the driver, nvlddmkm, logs event 153 three times, resetting the graphics card after a timeout. No other such event is in the last 20 days of the system log.
- 13:48:30 the game logs that its window is minimised and in the background, then `DXGI_ERROR_DEVICE_RESET` and ends.

## Cause

Not known. The game seems to put the resolution back when a fullscreen window loses the focus, so the hang came with that switch and not with the change to 1280x720. The mod touches neither the window nor the monitor, but it was loaded, so it is not ruled out. The same steps on the old version, 1280x720 and then a switch to another window, would tell.

## Fix

None yet.
