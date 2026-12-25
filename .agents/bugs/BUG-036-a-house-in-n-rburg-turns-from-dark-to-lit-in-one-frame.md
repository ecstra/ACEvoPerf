---
name: BUG-036-a-house-in-n-rburg-turns-from-dark-to-lit-in-one-frame
kind: bug
description: house_1_13 is nearly black beyond 218 m and lit within it, as the game's file has only zeros for the second set of texture places in its last step
updated: 2026-12-25
links: [bugs/BUG-031-houses-jump-to-a-finer-detail-with-no-blending-as-one-comes-closer.md]
author: ecstra
editor: ecstra
status: open
severity: nit
area: render
reported: 2026-12-25
---

## Problem

The owner on 2026-12-25 at 19:29, on the drive toward Nürburg. "a few seconds before that turn you can see the wierd house change its roofs color." And at 19:33, "It turns from dark to lit in a frame". He showed the house in the pictures of the pass.

## Evidence

- The house stands at (2956, 605, 5361) and is `nurburg/house_1_13/house_1_13_lod0.mesh`, 42 m long, with its place in the file itself. The passes of `logs/solid-1-20261225` and `logs/solid-2-without-20261225` show its roof at 0:34, 313 m away, with a brightness of 52 of 255, and at 0:36, 213 m away, with 80. It is the same in all four passes of the day.
- It has five steps. The last one starts at 120 m in the file, 218 m in the picture.
- In that last step `texcoords1` is 0 for every corner. The four finer ones have it. The house's materials read the maps for shading and roughness by that set, `Base_UVchannelPbr` is 1.
- So in the last step each pixel most likely reads the one texel at the corner of the shading map. What that texel holds was not read.
- Of the 1,994 models with more than one step in the files read, 3 lack the set in a step, `logs/tools/uvscan.py`, and only this one has a material that reads it.
- Between 103 and 32 m the roof also goes from a pattern of scales to tiles. That is not explained by this.

## Cause

A mistake in the game's file, as far as read.

## Fix

With BUILD-041 the swap fades over 24 m, so it no longer happens in one frame. The house stays dark beyond it. The whole cure is to draw the step before it from there on, which has 1,245 triangles against the 1,483 of the broken one, so it costs nothing.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The fade seen on this house in a pass with pictures from 0:34 to 0:40 | | agent | pending |
| 2 | The step before the broken one drawn in its place, if the owner wants it for one house | | agent | pending |

