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

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | A development build logs the tile pool's use and the video memory budget every second while driving | | agent | pending |
| 2 | The owner drives free roam with it, to see the pool full while textures blur | | agent | pending |
| 3 | A fix spec for the owner's ack, from what that run shows | | agent | pending |

