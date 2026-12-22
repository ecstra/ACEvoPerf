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

The old version, a development build of `0.5` in session `old-version-1-20261222`, went through the same steps the same day with no hang. It put the resolution back at 13:57:44 and at 13:58:59, and each time the window was gone within 0.4 s.

## Cause

Not known. The game puts the resolution back when its fullscreen window loses the focus, so the hang came with that switch and not with the change to 1280x720. One hang with the mod's changes against two clean switches without them puts the changes under suspicion, and is too little to say it is them.

- Every command list the game's timer saw had finished before the hang, so what hung is either the next frame or the switch of the monitor itself.
- The culling shader ends in time on a view of garbage, as a window shrunk to nothing would give it. A test in `acevo-culling` holds that.
- The old renderer's memory is given back at once since BUILD-014, where the game does it some frames later. That is the change nearest to a switch of the monitor, and not yet ruled out.
- With the changes the game held 4.4 GB of video memory at the switch against 3.9 GB without, since the old version had shrunk its pools by then.

The game's own `-dx12_dred` switch makes it log which step hung. The same steps with it, three times over, come next.

## Fix

None yet.
