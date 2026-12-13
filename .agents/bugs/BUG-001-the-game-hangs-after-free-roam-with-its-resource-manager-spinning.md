---
name: BUG-001-the-game-hangs-after-free-roam-with-its-resource-manager-spinning
kind: bug
description: leaving free roam, the game thread waits for a terrain task that waits for a pool slot only a new frame frees, so the window stops responding, on plain 0.10.1 too
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
status: fixed
severity: breaks
area: stability
reported: 2026-12-13
---

## Problem

After free roam the game can hang. The window stops responding, the frame counter keeps running in the first case, and only ending the process gets out. Plain 0.10.1 does it with no mod, so it is the game's own, and three of six free roam sessions on 2026-12-13 ended this way.

## Evidence

- 17:43, plain 0.10.1 with no mod: a free roam load logged its last profiler lines (`Track resources streaming took 15.59 s`, `Finished loading content\tracks\eifel\eifel.scene`, `thread boost OFF`), then the game hung until the owner force closed it. That session had shrunk its pools to a 512 MB texture pool and a 448 MB mesh budget after a settings change.
- 18:50, with the pass through development DLL: after about four minutes of free roam the owner paused and chose to quit to the desktop. The game's log stops in the pause menu's setup, and the window stopped responding.
- Thread stacks of the hung 18:50 process, read with `cdb` attached without stopping it: the `GameThread` and `Resource Manager Worker` 0, 1 and 2 were the four running threads, all inside the same stretch of the exe. The game thread sat at RVA `0x2A76643`, called from `0x2A78AE8` and `0x787100`, and the three workers at `0x2A76F7A`, `0x2A7683D`, `0x2A786EB` and `0x2A72CB8`. Every other thread was waiting, the mod's own sampler and DirectStorage's threads among them.
- In the 18:50 session video memory stood at 4.3 GB of a 4.9 to 5 GB budget and the process had 14.3 GB committed, so neither was exhausted.
- The stacks, a minidump of the hung process and both sessions' logs are in `logs/memory-diag-20261213/` and `logs/freeroam-stuck-20261213/` on the reference machine, which git ignores.
- 19:24, with the exception logging build: after free roam the owner quit to the main menu and the game hung while loading the menu's garage scene. No exception was raised in the process after the two NVIDIA's camera overlay raises at startup. A dump, four live snapshots of the threads a few seconds apart and the logs are in `logs/hang2-20261213/`.

## What the threads were doing

Read from the dumps and the live snapshots with the 0.10.1 exe, RVAs from the exe's base. Class names come from the exe's own type information.

- The 19:24 game thread sits in `GameScenePresenter`'s destructor (RVA `0x96F890`, which logs `GameScenePresenter dtor`), tearing free roam down. It calls into what the vtables it sets name as `TerrainRendererNew`'s destructor (RVA `0xC7D5D0`), which waits in `std::future::get` (RVA `0xBCB8F0`) on a `std::_Associated_state<int>`, a `std::promise<int>` that was never set.
- The resource manager workers do not stand still. Across the snapshots they switch fibers, run tasks and retry. A terrain task (RVA `0xBC3E10`, which sets up `TerrainRendererNew` textures) loads a texture (RVA `0x1E75C50`, then `0x1E89ED0`, which also holds the `[SRV Descriptors]` dump and `GpuUpload` requests) and waits in an allocation loop at RVA `0x1E82A10`. Two snapshots caught it there on two workers.
- That loop takes slots one at a time from a pool at `this+0xD3C0`, through the size class allocator at RVA `0x2A64880`. Where a take fails it yields its fiber, through RVA `0x2A78B10` and `SwitchToFiber`, and tries again, forever, unless a cancel flag passed in by its caller is set. The yield puts the task back on the scheduler's ring, so the workers spend nearly all their time in the scheduler's spinlock, which is what the 18:50 snapshot caught. The lock was never left taken, and the earlier reading of that one snapshot was wrong.
- The same object frees slots into three per frame lists picked by the frame counter modulo 3 (RVAs `0x1E91760` onward, with the counter at `this+0xC0D6A8`), so a freed slot only returns to the pool as frames advance. Frames advance on the game thread.
- So the game thread waits for the terrain task, the terrain task waits for a slot, and slots come back only when the game thread moves on to the next frame. The 18:50 game thread waited the same way from its main loop, at RVA `0x7870C0`, for a task counter to reach zero.
- `dx12_deferred_descriptor_commit`, new in 0.10 and on by default, defers streaming tier descriptor commits to the start of the frame. Its only reader (RVA `0x1E91670`) chooses between committing at once and queueing for the next frame. The frees go through the per frame lists either way, so turning it off would not break the wait.
- The hang needs the pool full at the moment free roam is torn down, which fits it striking some exits and not others. Ultra view distances keep more textures live, which makes a full pool likelier.
- 19:47, quitting free roam to the desktop after three clean quits to the menu, it hung again, with the game thread in its main loop as at 18:50. A loading thread read live sat in the same allocation loop under the same terrain task. The pool at `this+0xD3C0` held 16,384 of 16,384 units in use, peak 16,384, one size class, over a 1 GB heap named at `this+0xD3B8`, so it is the 1024 MB texture tile pool in 64 KB tiles, full. The cancel flag the loop checks is a local of its caller at RVA `0x1E75C50`, on the fiber's own stack, and read 0. The reads are in `logs/hang3-20261213/read/`.
- 20:12, the safety launch of the tile wait fix at 0.5 s with no window check: a Nürburgring session, two free roam visits and quits to the menu and the desktop all ran clean with no black or missing textures. No stop happened, so the cancel path did not run.
- 20:24, the fix launch with the player rule: a Nürburgring session and two free roam visits, quitting to the menu and to the desktop, ran clean. Leaving the first visit, texture loads passed through the tile wait 150,723 times in 10 s while frames stood still for 3.7 s, measured with PresentMon, and then the game moved on by itself, under the rule's 10 s, so the fix rightly did nothing. The stub is reached, and what the rule reads of the frame counter is not yet shown.
- 20:38, a check launch with the player rule and the frame stops logged: three free roam visits, quitting to the menu twice and to the desktop, ran clean, and no load waited on the tile pool at all, so the log had nothing to show. Tests then ran the real stub on the processor with the game's registers and read a frame counter laid out as the game's, which showed the reading right without a launch.
- Since the fix went in, seven exits from free roam over three launches ran clean, where three of six sessions hung before. None reached the fix's 10 s, so it has not yet been seen acting in the game.
- 21:12, the pool diagnostics launch: while driving, the fix's rule read the frame counter on 6,052,136 passes in 10 s with no read failing and the counter always moving, so it reads the game's frame counter right in the game too.

## Fix

The cause is a wait the game thread and a terrain task hold on each other. Leaving free roam, the game thread waits for a terrain task, that task waits for a slot in the full 1 GB texture tile pool, and slots come back only as the game thread draws frames. BUILD-005 points the slot loop's yield call at a stub of the mod's own, and once frames have stood still 10 s with the game thread's window reading as hung, it sets the cancel flag the loop already checks, so the game's own cancel path gives the tiles back and the teardown carries on. It is in `acevo-tile-wait` and the patch support in `acevo-hook`, commit dc0d1bd and the commits after it on `fix/hang-after-free-roam`.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | A development build logs every exception the game raises, its type and where it was thrown, without allocating in the handler | | agent | done |
| 2 | The owner drives free roam and quits until the hang comes back, so the log names what left the lock taken | | agent | done |
| 3 | The fix for the cause the log names | | agent | skipped |
| 4 | At the next hang, read the pool's free slots and the cancel flag from the running game, to see the pool full and whose flag it is | | agent | done |
| 5 | A fix spec for the owner's ack, from what that reading shows | | agent | done |
