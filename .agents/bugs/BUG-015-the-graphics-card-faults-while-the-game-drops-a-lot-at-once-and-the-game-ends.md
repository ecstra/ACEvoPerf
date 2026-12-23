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
- 2026-12-23, 20:36:45, session `jump-1-with-fixes-20261223`, the first launch of the jump test, with every fix on. The first round of 30 jumps went through and the second faulted within a second of jump 18, one of those that follow at once. **Five shader units on three parts of the chip faulted in the same second**, all `MMU Fault`, so it is software and not an unstable card. The owner had taken the undervolt off, and the memory at 300 MHz over stock ran stable for him all along. The game's report stops at an indirect draw, 255 of about 450 in its list, whose name the report leaves unclear between a reflection probe and `drawcallChunk #0.6`.
- 2026-12-23, 20:45:10, session `jump-2-no-fixes-20261223`, the same build and the same jumps with every fix left out. **It faulted too**, `MMU Fault` on two shader units, within a second of jump 7 of the fourth round, after 97 jumps. With the fixes it had taken 48. One fault each says nothing about which is likelier. The card stood still for 8 s until Windows reset it, and the owner's whole laptop hung with it.
- The driver named the same kind of fault on 2026-09-13, and another kind on 2026-08-01 and 2026-10-17. Which program ran then is not known.

## Cause

**None of the five fixes**, since it comes with all of them left out. Most likely the game's own, and not proven down to the line.

- **Something is freed while a frame that uses it is still being drawn.** Each fault came as the game let go of a lot, which speaks for it. Where the game frees textures, meshes and descriptors, and how many frames it waits first, is the next thing to read.
- The development build's own tools were on in all four, the GPU timer above all, and the wait watch of `acevo-tile-wait`, which no launch leaves out. Neither runs a shader or frees anything the game draws with. One launch of the jump test without them would close that gap.
- A driver fault.

The card's settings are ruled out. The owner put the first one down to an undervolt, and the third came without one, over the whole chip at once.

The jump test proves a fix, once there is one. It took 145 jumps for two faults, so about one in 70. At that rate 300 jumps, ten rounds and about 17 minutes, come through clean by luck less than 2 times in 100.
