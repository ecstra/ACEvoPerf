---
name: BUG-015-the-graphics-card-faults-while-the-game-drops-a-lot-at-once-and-the-game-ends
kind: bug
description: five times the graphics card faulted as the game jumped or let go of a lot, and a crash dump shows the ground being drawn with a texture that was deleted over a second before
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

- 2026-12-23, 21:19:44.9, session `jump-3-crash-dump-20261223`, every fix left out, under NVIDIA's crash monitor. It faulted 0.2 s after jump 25 of the first round, and **the monitor wrote a crash dump**, which the next part reads.

## Cause

**The ground is drawn with a texture that is no longer there.** That is what the crash dump of 2026-12-23 shows. How the ground came to the wrong texture is still open, and one dump does not prove that all five faults are the same one.

- The shader is the ground's own pixel shader, at RVA `0x3b24f90` in the exe, found by NVIDIA's hash of it. It failed at the place where it reads a ground material's roughness texture.
- The address was `0x135cbf2000`. The dump lists nine small textures that had the 64 KB around it one after the other. The last before the fault was deleted at 21:19:43.686 and the next was made at 21:19:45.921. The card finished its last good frame at 21:19:44.883 and faulted in the one after, so for 1.2 s nothing had been there.
- **The texture was never the ground's.** The nine are 256, 128 and 64 texels wide. The ground has 35 materials, and in a healthy frame, the capture of 2026-12-22, each of their roughness textures is 512 texels or wider. So the ground followed a number that led to another object's texture.
- A shader finds a texture by its number in one long list. The game hands a number back when its texture is deleted, and by the code read so far it leaves the old entry standing. Whoever still uses the number then reads memory that is gone, which a card answers with a fault. An emptied entry would read as black.
- The capture fits that. Of the 131,072 numbers 21,626 have no valid entry, where one that was never used holds an empty one.
- **Ruled out:** a material number too high for the table, since the files hold none and the unused places lead to an empty material. A ground texture deleted by the game, since none is that small. Copy space running out, since the game's warning about it is in none of the seven logs looked at.
- **None of the five fixes**, since it comes with all of them left out.
- The development build's own tools were on in all five, the GPU timer above all, and the wait watch of `acevo-tile-wait`, which no launch leaves out. Neither runs a shader or frees anything the game draws with. One launch of the jump test without them would close that gap.

The card's settings are ruled out. The owner put the first one down to an undervolt, and the third came without one, over the whole chip at once.

The jump test proves a fix, once there is one. It took 170 jumps for three faults, so about one in 57. At that rate 300 jumps, ten rounds and about 17 minutes, come through clean by luck less than once in 100.

## What the game's code does when it lets go

Read on 2026-12-23 in the exe of 0.10.2, stamp 0x6b22c5e3. Addresses are RVAs. It is reading alone, nothing here was watched in a running game.

- **The wait is right.** The start of a frame, `0x1F1C0D0`, waits until the card is done with the frame before the last, and only then frees, in `0x1EA0F10`. What is let go of during one frame is freed at the start of the second frame after it, by `0x1EA3B90`, from a list with three places. By then the card is done with the frame that let go of it.
- **What goes through that list:** textures, buffers, meshes, texture tiles and the numbers shaders find them by. The code that takes a buffer or a mesh apart hands it to the list each time it was looked at. Not every one of the 39 callers of the last step, `0x206D000`, was read.
- **One kind waits a frame less.** The memory that holds where each object stands, 384 MB with 256 MB behind it, and the memory that holds the materials' values have a list of their own with two places, `0x20AC9B0` in and `0x20AABA0` out. That memory is handed out again at the start of the next frame, while the card may still draw the last one. It looks wrong and is safe as far as read, since the new values are copied and the memory is moved on the card's one drawing queue, which finishes the last frame first.
- **The copies keep their order.** The waiting copies are sorted by place before they go out, `0x20ABB40`, with a sort that keeps equal ones in order, so a newer value is never lost to an older one.
- **How a stale number would fault.** The shaders of the main pass find textures and some buffers through numbers held in the material's and the object's values. A number that is only checked to be below 131,072 and names a thing already freed makes the shader read memory that is gone. The values that hold them were not watched, so whether that happens is open.

The game's own report cannot name the address. It prints `DRED Page fault Virtual Address: 0` and an empty list of freed things in all three reports that have the part. The game's switch for NVIDIA's crash tool, `dx12_nv_aftermath`, is there, but this build logs `GPU crash guard not available` and holds no trace of the tool's library.

## A possible fix

Proposed and not yet specced. It has two parts.

1. **Empty the entry when its number is handed back.** `0x1EA3B90` gives the numbers back at a moment when no frame in flight should need them any more. Writing an empty entry there makes a stale number read as black in place of a fault, for every shader and not the ground alone. It costs no video memory.
2. **Find who has the wrong number.** A development build can hold the ground's 35 materials against their textures on each frame and log the first that differs. That is the real mistake, and it may be behind BUG-017 too.

- **Holding everything back some frames longer** would not have helped. The texture had been gone for 1.2 s, about 70 frames.
- **The weakest point** is the first part standing alone. If two textures ever share one number, emptying it for one blanks the other. The second part would show that.

`docs/ops/measuring.md` says how a crash dump is taken.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Read how the game lets go of memory and how long it waits | | agent | done |
| 2 | The jump test once under NVIDIA's monitor, on the owner's word to install it | | owner | done |
| 3 | The cause from the dump, with a fix spec or a note that it is the game's to fix | | agent | pending |
| 4 | 300 clean jumps with the fix | | owner | pending |
