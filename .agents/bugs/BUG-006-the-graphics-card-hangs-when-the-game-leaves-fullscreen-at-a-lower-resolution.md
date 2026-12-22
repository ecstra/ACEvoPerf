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

First seen on 2026-12-22 in 0.10.2 with the development build of e800de7, session `four-fixes-1-20261222`.

- 13:48:05 the owner changed the resolution, which the game runs in fullscreen by switching the monitor's resolution. The renderer was built again and drew 298 frames at about 95 fps.
- 13:48:10.498 the game's log says `[Monitor] restoring display mode`. The last frame finished on the graphics card 12 ms later, and nothing after it.
- 13:48:28 the driver, nvlddmkm, logs event 153 three times, resetting the graphics card after a timeout. No other such event is in the last 20 days of the system log.
- 13:48:30 the game logs that its window is minimised and in the background, then `DXGI_ERROR_DEVICE_RESET` and ends.

The old version, a development build of `0.5` in session `old-version-1-20261222`, went through the same steps the same day with no hang. It put the resolution back at 13:57:44 and at 13:58:59, and each time the window was gone within 0.4 s. Only the first of the two is the same switch, since the second came from 1920x1080 fullscreen, where the monitor's resolution did not change.

The new version hung again at once when the owner repeated the steps with the game's `-dx12_dred` switch, session `crash-test-1-20261222`. The resolution was put back at 14:05:53.631, the last command list finished 9 ms later, and the driver reset the card at 14:06:11. Both monitors were black or broken for a while, the one on the AMD card too. The game's report named no unfinished step and no address, and the reason was `DEVICE_RESET`.

The tries so far, each a switch from 1280x720 fullscreen back to the desktop's 1920x1080.

| Session | Build | Time at 1280x720 before the switch | Result |
|---|---|---|---|
| `four-fixes-1-20261222` | four fixes | 4.9 s | hung |
| `old-version-1-20261222` | none of the fixes | 13.1 s | fine |
| `crash-test-1-20261222` | four fixes | 3.9 s | hung |

## Cause

Not known. The mod's four fixes are the main suspect, since it hung on both tries with them. The game's own fault is not ruled out, since the old version has made this switch only once and after a wait three times as long. The game puts the resolution back when its fullscreen window loses the focus, so the hang comes with that switch and not with the change to 1280x720.

A run that survives says little after one try, so each build makes the switch three times with a wait of 5 s, and the old version gets the same test before a fix of ours is blamed.

- Every command list the game's timer saw had finished before the hang, and the game's own report names none. So the switch of the monitor itself hangs, below Direct3D, and not a shader or a draw.
- This machine's `TdrDelay` is 16, so Windows waits 16 s before it resets the card, which is how long the freeze lasts.
- The development build can leave fixes out by name, listed in `acevo_leave_out.txt` in its home folder. The first launch goes without `pool-sizing`, which frees the old renderer early and keeps the pools large.
- The culling shader ends in time on a view of garbage, as a window shrunk to nothing would give it. A test in `acevo-culling` holds that.
- The old renderer's memory is given back at once since BUILD-014, where the game does it some frames later. That is the change nearest to a switch of the monitor, and not yet ruled out.
- With the changes the game held 4.4 and 4.2 GB of video memory at the switch against 3.7 without, since the old version had shrunk its pools by then.

## Fix

None yet.
