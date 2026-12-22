---
name: BUG-006-the-graphics-card-hangs-when-the-game-leaves-fullscreen-at-a-lower-resolution
kind: bug
description: the graphics card hung when the game put the desktop's resolution back after 1280x720 fullscreen, since the mod's pool fix had freed the old renderer early, and no longer does once the fix frees nothing
updated: 2026-12-22
links: [build-specs/BUILD-014-keep-the-texture-pool-through-a-graphics-change.md, build-specs/BUILD-018-keep-the-texture-pool-without-freeing-the-old-renderer-early.md]
author: ecstra
editor: ecstra
status: fixed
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

With `pool-sizing` left out and the other three fixes on, session `crash-test-2-20261222`, the owner made the switch four times with waits like those of the hangs, and none hung.

The tries so far, each a switch from 1280x720 fullscreen back to the desktop's 1920x1080, with the video memory the game held at that moment.

| Session | Build | Time at 1280x720 before the switch | Video memory | Result |
|---|---|---|---|---|
| `four-fixes-1-20261222` | four fixes | 4.9 s | 4,406 MB | hung |
| `old-version-1-20261222` | none of the fixes | 13.1 s | 3,744 MB | fine |
| `crash-test-1-20261222` | four fixes | 3.9 s | 4,197 MB | hung |
| `crash-test-2-20261222` | without `pool-sizing` | 6.1, 6.5, 4.1 and 3.7 s | 3,722 and three times 3,694 MB | fine four times |
| `crash-test-3-20261222` | none of the fixes, the texture pool held at 1,262 MB | 4.7, 4.2 and 3.9 s | 4,643, 4,565 and 4,565 MB | fine three times |
| `crash-test-4-20261222` | four fixes, the pool fix rebuilt as BUILD-018 | 3.9, 4.3 and 5.1 s | 4,359, 4,363 and 4,364 MB | fine three times |

The first switch of `crash-test-3-20261222` came from 1600x900 and the other two from 1280x720.

## Cause

The mod's own doing. BUILD-014 had the game free its old renderer before the new one was built, and the next time the game put the monitor's resolution back, the graphics card hung. The game puts it back when its fullscreen window loses the focus, so the hang comes with that switch and not with the change to 1280x720.

The call that hangs is the game's own, to Windows, to put the monitor's resolution back. In a clean run the game's window hears of it 0.3 s after `restoring display mode`, and in both hangs only once the card was reset, 20 s later. The renderer is remade after that call, so none of the mod's code for it runs in the hang. It is a state the first change leaves behind.

- **The early freeing is what is left.** The last launch had the same fixes, the same memory in use and the same waits as the hangs, both pools at full size, and only the early freeing gone. It made the switch three times with no hang.
- **More memory in use is ruled out.** The old version made the switch three times with 4.6 GB in use, more than in either hang.
- **The mesh budget kept at full size is ruled out**, since the last launch kept it at 1,154 to 1,222 MB through every change.
- **Not known** is what in the driver trips over it. The game itself frees the old renderer at the earliest 100 ms after the new one is built, and with the early freeing the new one was built in the memory and the descriptors the old one had just given up. Nothing of Direct3D's reports a fault.

- Every command list the game's timer saw had finished before the hang, and the game's own report names none. So the switch of the monitor itself hangs, below Direct3D, and not a shader or a draw.
- This machine's `TdrDelay` is 16, so Windows waits 16 s before it resets the card, which is how long the freeze lasts.
- The development build can leave fixes out by name, listed in `acevo_leave_out.txt` in its home folder.
- The culling shader ends in time on a view of garbage, as a window shrunk to nothing would give it. A test in `acevo-culling` holds that.

## Fix

BUILD-018, agreed with the owner on 2026-12-22. The mod frees nothing any more and only corrects the count the pools are sized from, so the game frees its memory when it always did.

## Verification

Session `crash-test-4-20261222`, 0.10.2, a development build of 8ed865d with all four fixes on. The renderer was remade 13 times and the game put the monitor's resolution back from 1280x720 three times, with no hang. No pool was remade.
