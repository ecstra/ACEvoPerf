---
name: BUG-015-the-graphics-card-faults-while-the-game-drops-a-lot-at-once-and-the-game-ends
kind: bug
description: four times the driver reported a shader reading memory that was gone, each time as the game let go of a lot, with the mod's fixes and without, so it is most likely the game's own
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

- **A frame is drawn with something the game has already let go of.** Each fault came as the game let go of a lot, which speaks for it. The simple form of it, that the game frees too early, was read for on 2026-12-23 and not found, see below. What is left is a frame that still names a thing from an older one.
- The development build's own tools were on in all four, the GPU timer above all, and the wait watch of `acevo-tile-wait`, which no launch leaves out. Neither runs a shader or frees anything the game draws with. One launch of the jump test without them would close that gap.
- A driver fault.

The card's settings are ruled out. The owner put the first one down to an undervolt, and the third came without one, over the whole chip at once.

The jump test proves a fix, once there is one. It took 145 jumps for two faults, so about one in 70. At that rate 300 jumps, ten rounds and about 17 minutes, come through clean by luck less than 2 times in 100.

## What the game's code does when it lets go

Read on 2026-12-23 in the exe of 0.10.2, stamp 0x6b22c5e3. Addresses are RVAs. It is reading alone, nothing here was watched in a running game.

- **The wait is right.** The start of a frame, `0x1F1C0D0`, waits until the card is done with the frame before the last, and only then frees, in `0x1EA0F10`. What is let go of during one frame is freed at the start of the second frame after it, by `0x1EA3B90`, from a list with three places. By then the card is done with the frame that let go of it.
- **What goes through that list:** textures, buffers, meshes, texture tiles and the numbers shaders find them by. The code that takes a buffer or a mesh apart hands it to the list each time it was looked at. Not every one of the 39 callers of the last step, `0x206D000`, was read.
- **One kind waits a frame less.** The memory that holds where each object stands, 384 MB with 256 MB behind it, and the memory that holds the materials' values have a list of their own with two places, `0x20AC9B0` in and `0x20AABA0` out. That memory is handed out again at the start of the next frame, while the card may still draw the last one. It looks wrong and is safe as far as read, since the new values are copied and the memory is moved on the card's one drawing queue, which finishes the last frame first.
- **The copies keep their order.** The waiting copies are sorted by place before they go out, `0x20ABB40`, with a sort that keeps equal ones in order, so a newer value is never lost to an older one.
- **How a stale number would fault.** The shaders of the main pass find textures and some buffers through numbers held in the material's and the object's values. A number that is only checked to be below 131,072 and names a thing already freed makes the shader read memory that is gone. The values that hold them were not watched, so whether that happens is open.

The game's own report cannot name the address. It prints `DRED Page fault Virtual Address: 0` and an empty list of freed things in all three reports that have the part. The game's switch for NVIDIA's crash tool, `dx12_nv_aftermath`, is there, but this build logs `GPU crash guard not available` and holds no trace of the tool's library.

## The next step, and why it is the best one

NVIDIA's Nsight Aftermath Monitor, part of Nsight Graphics, writes a crash dump for a game that has no support for it. With resource tracking on, the driver records the address of the fault, the size and format of what was there and whether it was already deleted, and the dump names the shader by its hash. That is from NVIDIA's guide to the monitor, read on 2026-12-23, and the reference machine's driver, 621.47, is new enough for all of it. Nothing of it was tried yet.

- **Holding everything back some frames longer** was the first idea. If the faults stopped, it would not say what was wrong, only that waiting hides it, and it would cost video memory on a card that has none to spare. It stays the way to test a cause once the dump names one.
- **More reading** has no end in sight, since the stale number may sit in any of the scene's own tables.
- **The weakest point** is that the tracking slows the driver, which may move the timing so far that the fault stays away. The jump test shows that within about 17 minutes. Whether the monitor gets on with the game's own crash report, which is always on, NVIDIA's guide does not say.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Read how the game lets go of memory and how long it waits | | agent | done |
| 2 | The jump test once under NVIDIA's monitor, on the owner's word to install it | | owner | pending |
| 3 | The cause from the dump, with a fix spec or a note that it is the game's to fix | | agent | pending |
| 4 | 300 clean jumps with the fix | | owner | pending |
