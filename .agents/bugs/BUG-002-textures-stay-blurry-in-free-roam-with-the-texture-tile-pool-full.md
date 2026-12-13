---
name: BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full
kind: bug
description: other cars and the ground under the grass stay blurry in free roam while video memory sits unused, with the fixed 1 GB tile pool full
updated: 2026-12-13
links: [bugs/BUG-001-the-game-hangs-after-free-roam-with-its-resource-manager-spinning.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: graphics
reported: 2026-12-13
---

## Problem

In free roam, textures on other cars stay blurry and the ground under the grass is always blurry, while about 700 MB of the video memory budget sits unused. The owner saw it on 2026-12-13 on the reference machine at Ultra view distances, a traffic fire truck among the blurry cars.

## Evidence

- The free roam baseline had video memory at 4.2 to 4.3 GB of a 4.9 to 5 GB budget while textures blurred.
- At startup the game logs `[Tile Pool] sized to 1024 MB`, a fixed heap for the tiles of streamed texture tiers, sized the same whatever the budget.
- At the 19:47 hang the tile pool held 16,384 of its 16,384 tiles of 64 KB in use (BUG-001). A full tile pool leaves no room for a sharper tier of any texture until another is dropped.
- Not yet seen: how full the tile pool runs while driving, and whether the blurry textures are the ones waiting for tiles.
- 20:24, a free roam exit logged 150,723 passes of texture loads waiting on a tile in 10 s, so the pool was full then.

## How the game sizes its pools

Read from the 0.10.1 exe, RVAs from its base.

- At startup the tile pool is made at 1024 MB, 16,384 tiles of 64 KB, through RVA `0x1E92A30`, which logs `[Tile Pool] sized to`.
- Then RVA `0x1ED5E50` sizes the mesh budget (RVA `0x1E842C0`) and the texture pool (RVA `0x1E844B0`) from a remainder, the budget less what is in use at that moment.
- The texture pool is `0.8 x 0.5 x remainder`, clamped between a floor of 512 MB (a global at RVA `0x672CE2C`) and a cap at `+0xD3CC` of the streaming object, 1433 MB in the 19:47 session. The 0.8 holds 20 percent of the remainder back as a margin, and the 0.5 splits the rest evenly with the meshes.
- The result is applied only where it differs from the current size by 100 MB or more. On the reference machine the remainder at startup is 2797 MB, which gives 1118 MB, 94 MB over the 1024 MB the pool starts at, so in most sessions the pool stays at 1024 MB. It was resized only in the two sessions whose remainder was 2897 MB, to 1158 MB.
- The sizing runs at startup and after a video settings change, never at a load, so a settings change mid session shrinks the pools for good, to 512 MB and a 448 MB mesh budget in the 17:41 session.
- The `tile_pool_mb` flag skips the sizing and `force_canonical_pool_sizes` takes the cap, both off by default.
- In free roam the game's own report puts video memory at 4.4 GB of a 5.0 GB budget, 3.6 GB of it its own resources and about 680 MB other objects it does not track, which grow from 380 MB at the menu.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | A development build logs the tile pool's use and the video memory budget every second while driving | | agent | pending |
| 2 | The owner drives free roam with it, to see the pool full while textures blur | | agent | pending |
| 3 | A fix spec for the owner's ack, from what that run shows | | agent | pending |

