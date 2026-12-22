---
name: BUILD-014-keep-the-texture-pool-through-a-graphics-change
kind: build-spec
description: a graphics change no longer halves the texture pool and the mesh budget, since the mod answers the game's sizing from the memory in use once the old screen buffers are gone
updated: 2026-12-22
links: [bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md, docs/research/where-the-video-memory-goes-2026-12-22.md, plans/rust-rewrite-for-0-10.md]
author: ecstra
editor: ecstra
status: draft
branch: fix/texture-pool-after-a-graphics-change
born: 2026-12-22
---

## Goal

Changing any graphics setting in a session cuts the texture pool from about 1,136 to 562 or 512 MB for good, and textures turn to mush while memory sits free (BUG-002). The game sizes its pools in the second when the old and the new screen buffers both exist. After this, the pools keep their size through a change, shrink only by what truly does not fit, and grow back when room returns.

## Behaviour

- The first sizing at startup is the game's own, untouched.
- At every later sizing the mod works out the settled use, which is the memory in use now, less the old copies the change is about to free. It takes them from the game's own tally by kind. A kind that grew in the change is being remade, so the amount it held before the change is what goes.
- Where the settled use is at most 92 percent of the budget, the texture pool and the mesh budget keep their size. The pool is not remade, so textures stay sharp and nothing loads again.
- Where a pool stands below its startup size and the settled use leaves room, it grows back, up to its startup size and never past 88 percent of the budget.
- Where the settled use is above 92 percent, both give up the overshoot evenly, down to 90 percent, and never go below the game's own floors.
- The mod hands its answer to the game's own resize, so the game still does the waiting and the remaking at its own safe point.
- One log line per change says what the game would have picked, what the mod picked, the settled use and the budget. Two seconds later a development build logs the real use beside the settled figure.

## Edge cases

- Any value the mod needs cannot be read, or a budget reads as 0. The game's own answer stands, with one log line.
- No reading from before the change, such as a change in the first second. The game's own answer stands.
- Several changes within two seconds. Each works from the last reading taken before the first of them.
- A jump in resolution that no longer fits. Both pools shrink by the overshoot and no more.
- A change at the menu with no world loaded. The settled use is low, so the pools keep or regain their startup size.
- The `tile_pool_mb` or `force_canonical_pool_sizes` setting is on. The mod does nothing, since the player or the game chose a fixed size.
- A game build whose patch spots the mod does not hold, or bytes that differ. The fix stands down with one line, as every patch does.
- Proton. The same rule runs on the numbers the game itself uses there, and stays stated as untested.

## Out of scope

- Winning back wasted memory, step 3 of the order in the plan `rust-rewrite-for-0-10`.
- Growing the pool past its startup size, and textures that stay blurry at the full pool, the rest of BUG-002.
- The game's sizing at startup.

## Decisions

- The two calls inside the game's sizing, one for the meshes and one for the textures, are pointed at the mod. Each returns a size in MB, or 0 for no change, which is what the game's own functions return. So no code of the game's resize is replaced.
- The settled use comes from the game's tally by kind, and not from a wait of a second, since the sizing runs once per change and the mod has no safe point of its own to run it later.
- 92 percent comes from the drives of 2026-12-13, where free roam ran at full speed up to 92.7 percent of the budget and lost 8.5 ms a frame at 93 to 95.
- A fixed floor alone, as a mod for Control uses, is not enough, since a jump in resolution would then run past the budget.
- The tally is read at most once a second, from a call the game already makes into the mod, so the mod needs no thread for it.

## Proof

- `brain gates` green, with tests over the numbers of the 2026-12-17 drive, over a jump in resolution that does not fit, over growing back, and over each edge case that falls back to the game.
- The owner's drive with a development build. Free roam, then three graphics changes, one of them a higher resolution and back, then the Nürburgring. The log shows the pool kept at its startup size, the real use within 100 MB of the settled figure, and use under 92 percent. The owner sees textures as sharp after each change as before it, and the frame rate is no lower.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The tests | | agent | pending |
| 2 | The patch spots of both sizing calls and the tally's places, per game build | | agent | pending |
| 3 | The feature crate with the rule, and its log lines | | agent | pending |
| 4 | The development build's check two seconds after a change | | agent | pending |
| 5 | The docs and BUG-002 | | agent | pending |
| 6 | The gates green | | agent | pending |
| 7 | The owner's drive | | agent | pending |

