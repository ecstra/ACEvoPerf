---
name: BUG-015-the-graphics-card-faults-while-the-game-drops-a-lot-at-once-and-the-game-ends
kind: bug
description: twice the driver reported a shader reading memory that was gone, both times as the game let go of textures, once in free roam and once on a jump in a replay, and whether the game or the mod is behind it is open
updated: 2026-12-23
links: [build-specs/BUILD-020-the-ground-asks-for-room-before-it-loads-so-the-texture-pool-no-longer-jams.md, docs/systems/replays.md]
author: ecstra
editor: ecstra
status: open
severity: breaks
area: stability
reported: 2026-12-23
---

## Problem

The game froze for some seconds and ended with a graphics card error, on 2026-12-22 while driving in free roam and on 2026-12-23 as the owner jumped about in a replay.

## Evidence

Both on 0.10.2 with a development build that has every fix on. The driver, `nvlddmkm`, names the same fault in the system log both times, event 13, `Graphics SM Warp Exception` with `MMU Fault` and the code `0x8050017`. A shader read memory that was not there.

- 2026-12-22, 22:31:06, session `verify-6-room-20261222`, on GPC 1, TPC 2, SM 1. The game's own report stops in the main pass, list `drawcallChunk #0.3`, at draw 210 of 492, a direct draw. Those are the cars for the most part. The streamer had 9 textures fewer at its next pass.
- 2026-12-23, 10:06:33, session `replay-2-20261223`, on GPC 1, TPC 4, SM 0, the second in which the owner jumped to another place in a free roam replay. The texture pool fell from 19,876 to 17,230 tiles within a quarter second, 165 MB let go at once. The game's report is missing this time, since a loading thread met the lost card first.
- No load was cancelled by the mod in either, no pool was made anew, and the ground had waited for room 2 and 6 times.
- The second drive of 2026-12-22, seven minutes with the same build, had no fault, and neither had the drives before BUILD-020.
- 2026-12-23, 10:14 to 10:18, session `crash-a-no-fixes-20261223`, the same replay with every fix left out. No graphics card fault, through more jumps than the session before, 22 bursts of new loads against 15. The largest amount of texture memory let go at once in the replay was 95 MB, where the fault had come at 165. The launch ended in another crash of the game's own, BUG-016, brought on by jumping faster than the game can load. So it says nothing for sure. It leans towards one of the fixes, and one launch each is too little to blame them.
- The driver named the same kind of fault on 2026-09-13, and another kind on 2026-08-01 and 2026-10-17. Which program ran then is not known.

## Cause

Open. Three are left.

- **Something is freed while a frame that uses it is still being drawn.** Both faults came as the game let go of textures, which speaks for it. It can be the game's own doing or one of the mod's fixes.
- **The card's settings.** The owner put the first one down to an undervolt. Four earlier faults had hit GPC 1, SM 1, and this one hit SM 0 with the core back at its usual limit, so that explanation is weaker now. The memory ran 300 MHz over stock both times.
- A driver fault.

The replay is the way to tell, since a jump brings it on. Jumps by hand are never the same twice and can outrun the game, so the test build makes them itself, the same places at the same pace, with the fixes on and with them left out through `acevo_leave_out.txt`. The card runs at stock for both. If only the launches with the fixes fault, they come back one by one.
