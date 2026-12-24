---
name: BUG-027-textures-and-models-keep-less-memory-after-going-to-a-much-larger-picture-and-back
kind: bug
description: after supersampling at 200 percent and back in free roam both budgets came out a fifth smaller for the rest of the session, since the larger renderer was taken for part of the world
updated: 2026-12-24
links: [bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md, build-specs/BUILD-028-the-texture-pool-takes-what-the-card-has-left.md]
author: ecstra
editor: ecstra
status: open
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

Read from the numbers and not yet from the code. The count takes a renderer's size as it is built. What a much larger picture needs seems to come after that, some 600 MB, so the count has it as part of the world. The world past the 800 MB the game sets aside for it then comes off both budgets, `Count::corrected` in `crates/acevo-pool-sizing/src/rule.rs`.

## Fix

None yet. The world does not grow by 600 MB in two minutes on one road, so a jump of that size is the renderer's. The parked BUILD-028 keeps a pool that is close to the size it had, but 271 MB is more than it lets pass.
