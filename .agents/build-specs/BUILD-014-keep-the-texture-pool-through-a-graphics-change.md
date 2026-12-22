---
name: BUILD-014-keep-the-texture-pool-through-a-graphics-change
kind: build-spec
description: a graphics change no longer halves the texture pool and the mesh budget, since the old renderer's memory is really freed before the game counts, and the loaded world is not paid for twice
updated: 2026-12-22
links: [bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md, docs/research/where-the-video-memory-goes-2026-12-22.md, plans/rust-rewrite-for-0-10.md]
author: ecstra
editor: ecstra
status: closed
branch: fix/texture-pool-after-a-graphics-change
born: 2026-12-22
done: 2026-12-22
---

## Goal

Changing any graphics setting in a session cuts the texture pool from about 1,136 to 562 or 512 MB for good, and textures turn to mush while memory sits free (BUG-002). Two mistakes in the game's own sum cause it, both read from the 0.10.2 exe and matched to the drive of 2026-12-17. The old renderer is thrown away after the queue of memory to free was emptied, so it is still counted. And the 800 MB set aside for the world come off again when the world is already loaded and counted.

After this the game's own sizing gets true numbers, so the pools keep their size through a change and shrink only by what truly does not fit.

## Behaviour

- When the game changes its graphics settings it destroys the old renderer while the GPU is idle. The mod then has the game empty its queue of memory to free once more, with the game's own function, before the new renderer is built. So the old and the new screen buffers never exist together, and the jump of 620 to 740 MB is gone.
- At every sizing after the first, the reserve of 800 MB is lowered by what the world already holds, down to 0. What the world holds is the use beyond the pools right after the old renderer is gone, less the same figure taken at startup before the first renderer was built.
- The game does the rest itself, its shares, its floors and caps, its rule to leave a size alone that differs by less than 100 MB, and its resize. Its log line then shows the true remainder.
- On the numbers of 2026-12-17 this gives a pool of about 1,132 MB against the 1,136 in place, so the pool is not remade and no texture loads again.
- A jump to a resolution that needs more memory lowers the remainder by just that, and a jump back raises it again, so the pool grows back.
- One log line per change says how much memory the emptied queue gave back, what the world holds and the reserve used.

## Edge cases

- The use cannot be read, at startup or at the change. The reserve stays at the game's 800 MB, with one log line, and the queue is still emptied.
- A change at the menu with no world loaded. The world holds about nothing, so the reserve stays whole and the game's sum is the one it made at startup.
- The world holds more than 800 MB. The reserve is 0 and never less, and the use beyond it counts as the game counts it.
- The use after the change reads lower than at startup. The world's share is 0.
- Several changes in a row. Each destroys and empties before it builds, so none sees another's leftovers.
- The first renderer at startup. There is nothing to destroy, and its sizing stays the game's own.
- The `tile_pool_mb` or `force_canonical_pool_sizes` setting is on. The game skips its sum, and the mod only empties the queue.
- A game build whose patch spots the mod does not hold, or bytes that differ. The fix stands down with one line, as every patch does.
- Proton. The same rule runs on the numbers the game itself uses there, and stays stated as untested.

## Out of scope

- Winning back wasted memory, step 3 of the order in the plan `rust-rewrite-for-0-10`.
- Growing the pool past its startup size, and textures that stay blurry at the full pool, the rest of BUG-002.
- The game's sizing at startup.

## Decisions

- The first draft guessed how much memory would be freed and overruled the game's answer with limits of our own. The owner asked whether it was the best way, and it was not. Correcting the two numbers the game gets wrong leaves its own sum in charge and needs no guess and no limit.
- The queue is emptied by the game's own function, in the place where the GPU is known to be idle, as the game's shutdown does after each part it destroys. Waiting a second for it to empty by itself is out, since the sizing runs inside the building of the renderer.
- Never letting the pool shrink, as a mod for Control does with a fixed floor, is out, since a jump in resolution would then run past the budget.
- A pool made of pieces that grows and shrinks while driving is the better design in the long run, and Snowdrop has one. It belongs to winning memory back, step 3 of the order, and this fix stays right under it.
- The calls that are pointed at the mod are the queue emptying, the destroying and the building inside `0x8FC2D0`, at `0x8FC327`, `0x8FC342` and `0x8FC388`, and the two reads of the remainder inside the sizing at `0x1EA1C2B` and `0x1EA1E2B`, all on 0.10.2. The first renderer at startup is built through the same call, with no old one to destroy. 0.10.1 gets its own places or stands down.
- The figure the mod compares is the game's own remainder, read through the game's own function before each renderer is built. The budget and the reserve cancel out between two readings, so the mod needs neither the budget nor the tally.
- The weakest point is emptying the queue at a moment the game does not. It was checked against the drive of 2026-12-17, where the game's own resize emptied the same queue with the old renderer in it 100 ms after the count, and use fell from 4,998 to 4,446 MB with no crash.

## Proof

- `brain gates` green, with tests over the numbers of the 2026-12-17 drive, over a jump in resolution that does not fit and back, over a change at the menu, and over each edge case.
- The owner's drive with a development build. Free roam, then three graphics changes, one of them a higher resolution and back, then the Nürburgring. The log shows no jump in video memory at a change, the remainder within 100 MB of the startup one where the settings are the same, and the pool kept. The owner sees textures as sharp after each change as before it, no crash, and a frame rate no lower than before the change.

## Changes

- 2026-12-22, before the build. The method changed from guessing the freed memory to freeing it before the game counts. Steps 2 to 4 belonged to the first draft, and steps 8 to 10 take their place and come before step 5.
- 2026-12-22, after the drive. The pools held, and the graphics card hung on both tries when the monitor's resolution was put back (BUG-006). BUILD-018 takes the early emptying of the queue out again and corrects the count alone, so the Behaviour above no longer stands where the two differ.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The tests | | agent | done |
| 2 | The patch spots of both sizing calls and the tally's places, per game build | | agent | skipped |
| 3 | The feature crate with the rule, and its log lines | | agent | skipped |
| 4 | The development build's check two seconds after a change | | agent | skipped |
| 5 | The docs and BUG-002 | | agent | done |
| 6 | The gates green | | agent | done |
| 7 | The owner's drive | | agent | done |
| 8 | the patch spots of the five calls under Decisions, per game build | | agent | done |
| 9 | the queue emptied after the old renderer is destroyed | | agent | done |
| 10 | the feature crate with the rule for the reserve, and its log line | | agent | done |

