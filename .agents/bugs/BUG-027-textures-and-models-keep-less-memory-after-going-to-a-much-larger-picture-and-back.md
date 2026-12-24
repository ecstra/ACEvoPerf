---
name: BUG-027-textures-and-models-keep-less-memory-after-going-to-a-much-larger-picture-and-back
kind: bug
description: after supersampling at 200 percent and back in free roam both budgets came out a fifth smaller for the rest of the session, since the larger renderer was taken for part of the world
updated: 2026-12-24
links: [bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md, build-specs/BUILD-028-the-texture-pool-takes-what-the-card-has-left.md]
author: ecstra
editor: ecstra
status: fixed
severity: bug
area: memory
reported: 2026-12-24
---

## Problem

The owner on 2026-12-24 at 21:20, after supersampling at 200 percent and back in free roam. Houses, roads and cars snap into place far more often than without a change.

## Evidence

Session `ground-after-20261224`, the code of the shared model memory with the fix of BUG-026.

| | Texture pool | Models' budget | Models held back by it | Models short of their step |
|---|---|---|---|---|
| Before the change | 1,264 MB | 1,264 MB | 0 of 193 s | 0.0 |
| At 200 percent | 1,264 MB | 1,224 MB | 0 of 117 s | 0.1 |
| Back at the first settings | 993 MB | 993 MB | 39 of 94 s | 8.4 |

- On the way back the mod's line has 775 MB for the new renderer and 1,476 MB for the loaded world, where the world had 849 MB two minutes before on the same road.
- On the way there the renderer for 200 percent was counted at 957 MB, no more than the one at startup.
- After supersampling at 150 percent and back, session `ground-before-20261224`, the pool stayed and the models' budget went from 1,224 to 1,142 MB. No model was held back there.

## Cause

The mod's own count, `Count::corrected` in `crates/acevo-pool-sizing/src/rule.rs`. It took a renderer's size as the pools are sized, at the end of its building, and 230 MB more came right after that, 5,444 MB in use a quarter second later in place of 5,214. It also held that size against the one at startup, 908 MB, in which some 300 MB of other things are counted. So the renderer for 200 percent looked 49 MB larger than the first one and was 641 MB larger, by what was in use before the change and once the old one was gone. At the way back the missing 592 MB were taken for the world's, and what the world has past the 800 MB the game sets aside comes off both budgets.

A test with the numbers of the session gives the old count's 2,484 and 1,476 MB to the megabyte.

## Fix

Measure again once the renderer has settled. 60 frames after each new one, when the old one is gone and the last pieces have come, the mod asks the game for its remainder once more. What that differs by from the one before the change is the difference of the two renderers, since the world is the same a second later. The next change goes by that, and gives 3,076 MB in this session, which leaves the pool of 1,264 MB as it is.

Weighed and left. Holding on to the size the pool had, as BUILD-028 does, hides a wrong count and lets a larger one through. Taking the world as never larger than it was before would be wrong after a race with many cars.

2026-12-24, 21:59, session `car-1-20261224`. At 200 percent the pool went from 1,264 to 1,134 MB, since that renderer was counted at 1,233 MB this time, and the one settled at 492 MB beyond the startup's. On the way back the models got 1,197 MB and were never held back in 132 s, where it was 39 of 94 s before. The pool stayed at 1,134 MB, since the 1,197 there was room for are within the 100 MB the game overlooks. So the session ends 130 MB of textures short in place of 271. What is left is the pool that does not grow back for less than 100 MB.
