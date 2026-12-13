---
name: BUG-004-the-terrain-shows-through-the-road-in-free-roam
kind: bug
description: patches of blurry ground show over the road surface in free roam, with stepped edges, at the 21:14 roundabout
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
status: open
severity: bug
area: graphics
reported: 2026-12-13
---

## Problem

In free roam the terrain's ground shows through the road in irregular patches, with a blurry ground texture over the asphalt and the road's edge lines. The owner saw it on 2026-12-13 at 21:14 at a roundabout near a parking area, on the reference machine at Ultra view distances, with the pool diagnostics build.

## Evidence

- The owner's Steam screenshot of 21:14:58 shows patches of gravel coloured ground laid over the road ahead of the car and around a traffic car, with sharp stepped edges, and the ground's texture there low resolution. It is kept with the launch's logs in `logs/pools-1-20261213/`.
- The 0.10 changelog lists collision masks for terrains that overlap road meshes in free roam and extended road and terrain visibility in the main view, so the terrain meeting the roads is known ground for the game.
- The terrain sets its `lod_factor` to 3.0, so a coarse terrain level may rise above a road mesh near the camera. That is a guess.
- Not yet seen: whether it follows the view distance or ground quality settings, the texture streaming, or the camera's distance.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The owner notes where it shows and whether it changes with distance or settings, from the same spot | | agent | pending |
| 2 | A cause from the terrain's level of detail around the roads | | agent | pending |
| 3 | A fix spec for the owner's ack, or a note that it is the game's to fix | | agent | pending |

