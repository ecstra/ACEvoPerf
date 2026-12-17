---
name: free-roam-vegetation-split-2026-12-17
kind: doc
description: what grass, vegetation wind, far trees and all small vegetation cost of free roam's geometry passes, one setting at a time from one parked view on 0.10.2
updated: 2026-12-17
links: [docs/research/free-roam-gpu-steps-2026-12-17.md, docs/research/lighter-content-through-the-package.md, bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md]
author: ecstra
editor: ecstra
---

# Free roam vegetation split 2026-12-17

The second GPU timing launch, on 0.10.2+release.122 on the reference machine. The car stood still at one spot in free roam with forest and grass in view, and the owner changed one graphics setting at a time through the game's menu, about 30 to 50 seconds each, with every other setting as in `docs/research/free-roam-gpu-steps-2026-12-17.md`. No change asked for a restart. The session lives in `logs/vegetation-split-1-20261217/`, which git ignores, and the stretches came from the game's own log, which writes the whole settings block at each change.

## GPU ms a frame

| Step | All on | Grass off | Wind off | Trees to 750 m | Vegetation distance 0 |
|---|---|---|---|---|---|
| Main pass, solid objects | 5.94 | 5.21 | 5.59 | 5.62 | 5.14 |
| Depth pre-pass, static | 0.53 | 0.52 | 0.55 | 0.53 | 0.46 |
| Depth pre-pass, dynamic | 2.94 | 2.41 | 2.72 | 2.75 | 2.16 |
| Sun shadows | 1.06 | 1.04 | 1.08 | 1.10 | 1.08 |
| GPU culling | 0.36 | 0.27 | 0.33 | 0.28 | 0.23 |
| The three geometry steps | 9.41 | 8.14 | 8.86 | 8.90 | 7.76 |

All on is grass Ultra, wind on, trees 6000 m and vegetation 1000 m. Each column changes one setting from it. Vegetation distance 0 takes away all small vegetation, grass among it, and the owner saw that.

## What it means

- At this view, all small vegetation with the grass costs about 1.7 ms of the 9.4 ms of geometry, grass alone about 1.3 ms, the wind about 0.6 ms, and trees beyond 750 m about 0.5 ms.
- About 7.8 ms of geometry stays with every vegetation setting at its lowest but the trees, against 4.3 ms on the Nürburgring. So most of free roam's extra geometry is not grass or small plants. The terrain, the buildings and objects out to 5000 m, the near trees and the level of detail are what is left, and the menu's ground quality, object distance, overall distance and level of detail would split them the same way.
- The wind costs mostly in the dynamic depth pre-pass and the main pass, so swaying vegetation is drawn as moving geometry.
- Sun shadows did not move with any of these settings.
- Reflection probes and mirrors rose by about 0.3 ms after the first change and stayed there, so the whole frame is not compared across columns, only the geometry steps.

## The texture pool

The first change shrank the texture pool from 1136 MB to 562 MB and the next to 512 MB, from what was free at that moment, and the owner saw textures go to mush, the fault BUG-002 records, still there on 0.10.2.

## Where evidence is thin

One parked view, about 30 to 50 seconds a setting. A view with more forest or more grass would split differently, and the near trees were never turned off.
