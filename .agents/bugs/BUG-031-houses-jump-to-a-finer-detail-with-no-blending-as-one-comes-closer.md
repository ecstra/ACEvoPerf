---
name: BUG-031-houses-jump-to-a-finer-detail-with-no-blending-as-one-comes-closer
kind: bug
description: each part of a house swaps its whole model at fixed distances of its own, from 9 to 273 m, for one with about twice the triangles and at times another surface, and the game blends none of it
updated: 2026-12-25
links: [bugs/BUG-028-cars-and-houses-flash-in-other-places-more-often-after-a-graphics-change-and-at-low-frame-rates.md, docs/research/free-roam-frame-capture-2026-12-22.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-25
---

## Problem

The owner on 2026-12-25 at 09:35. "clarity pop-in (houses pop in random detail when closer, easily seen in the replays screenshots)". At 10:04. "Did you find the house calrity jumps? ... (not mod issue, happens in the game itself somehow)."

## Evidence

- Read from a frame of free roam captured on 2026-12-22 and from the game's mesh files, `logs/tools/pop_lodpop.py`. The distances are the ones in the files times 1.82, which the captured frame has for the main view. It is taken to come from the view distance settings and the lens, which was not checked.
- All 370 buildings of that frame have a blend of 0 m at every switch. Grass has 1 to 5 m and trees 1.5 to 30 m, so the game can blend.
- Of the house meshes in the files 356 have more than one detail step. The first switch comes at 9 to 91 m, 45 m in the middle, and more follow at 64, 91, 136, 182 and 273 m. A step farther away keeps 44 of 100 triangles in the middle.
- In 80 of the 356 the materials change at a switch too, so the surface itself looks different.
- **Why it looks random.** A house is made of several meshes and each has distances of its own, 3 different ones in the middle and up to 14 in one folder of parts. So its parts jump one after the other.
- **Not late loading**, as far as looked at. None of the buildings in view missed a step it should have shown, and in the drives of 2026-12-25 no more than one model at a time was short of what it wanted.
- The replay's pictures are 2 s apart, so they show houses before and after a switch and not the switch.

## Cause

The game swaps one model for another in one frame. The culling shader takes the width of the blend from each object, `levelFadesOver` in `culling.hlsl`, and houses have none.

## Fix

None yet. The mod's own culling shader is where the width is read, so a blend could be given there. Whether the shaders of houses honour one is not known, and where they do not, both models would be drawn into each other. Two models at once for some metres cost frame time.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Whether the shaders that draw houses can blend, read from the captured frame | | agent | pending |
| 2 | A fix spec for the owner's ack | | agent | pending |

