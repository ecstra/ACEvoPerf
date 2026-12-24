---
name: BUG-013-some-traffic-cars-slide-with-still-wheels-and-vanish-after-a-crash
kind: bug
description: in free roam some of the traffic slides along with wheels that do not turn, sunk into the ground to the rims, and a traffic car that crashed is gone after a while
updated: 2026-12-24
links: [bugs/BUG-004-the-terrain-shows-through-the-road-in-free-roam.md, bugs/BUG-012-the-world-map-and-the-small-map-stop-loading-in-free-roam.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-22
---

## Problem

The owner's words on 2026-12-22, "the vehicles (npc) tires are not moving and are under the ground (it looks like some, only some, npc vehicles are just sliding on ice)" and "they just disappear in a while if they crash".

## Evidence

- 0.10.2 under PIX with the player build of 50def09, which has none of the four drawing and memory fixes, session `captures-2-20261222`. A screenshot in that folder shows a car with its rims cut off by the ground.
- Only some of the cars do it. Not yet seen is whether it follows the distance, how full the texture pool is, or PIX, and whether it happens in normal play.
- 2026-12-24, session `order-2-20261224`, picture `truck.webp`, a fire truck driving beside him. The owner says it "is wobbling up and down".
- 2026-12-24, 17:18, the owner in chat, "traffic jumping up and down randomly through the road and in the air".

## Cause

Not known. The sinking goes with the road's surface that comes in late, BUG-004. The still wheels may be a coarse model that stays up since the finer one waits to load, a guess. The cars that vanish after a crash are probably the game clearing its traffic away, which would be no fault.

## Fix

None yet. Looked at again with the memory step, once a development build shows what waits to load.
