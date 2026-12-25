---
name: BUG-033-knocked-over-things-fall-through-the-ground
kind: bug
description: in free roam banners and tufts of grass that the car knocks loose fall through the ground instead of lying on it
updated: 2026-12-25
links: [bugs/BUG-013-some-traffic-cars-slide-with-still-wheels-and-vanish-after-a-crash.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-25
---

## Problem

The owner on 2026-12-25 at 11:33, of free roam. "Even fallen grass and banners just fall through the ground."

## Evidence

- He names it beside the traffic cars that sink when touched, and as something that happened before the mod's newest fix as well.
- The game's log says of the Eifel at every load "Terrain ... ground collision streamed around cars, 230 quadrants", and four pieces are built as the drive starts. So the ground is only solid near cars.
- No recording shows such a thing yet, since the recorder leaves out what is smaller than a car.

## Cause

Not known. The traffic cars that sink have a solid shape without wheels, BUG-013, which banners and grass do not explain. Whether loose things are meant to meet the ground at all is the first thing to read. A game may leave that out on purpose and clear them away.

## Fix

None yet.
