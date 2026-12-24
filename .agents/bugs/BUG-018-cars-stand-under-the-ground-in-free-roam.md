---
name: BUG-018-cars-stand-under-the-ground-in-free-roam
kind: bug
description: through a hole where the ground had not loaded the owner saw several cars standing below it, on the Eifel map near the start of the replay
updated: 2026-12-24
links: [bugs/BUG-013-some-traffic-cars-slide-with-still-wheels-and-vanish-after-a-crash.md, bugs/BUG-004-the-terrain-shows-through-the-road-in-free-roam.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-24
---

## Problem

Several cars stand below the ground near the start of the Eifel replay. The ground hides them as long as it is loaded. Seen by the owner on 2026-12-24 through a hole in it, on 0.10.2 with the test build of 3187929 and five of the six fixes left out.

## Evidence

- The owner on 2026-12-24 at 09:35, in chat: "BLack holes appeared only in the starting area whenever the car went there. but LOOK. Why are there cars underground?"
- His screenshot, `18.webp` in session `entries-1-alone-20261224`, shows a silver coupe, a small hatchback and the back of a third car below the edge of a car park, and a white one just under a strip of grass. Cars of the same two kinds stand on the car park above.
- The owner on 2026-12-24 at 13:59, as the same replay loaded, session `ground-1-20261224`: "in the early loading, starting area, i can see multiple layers of cars on top of one another below the ground (i provided an SS before that showed only one layer, I see multiple layers now)". This copy of the replay has its traffic turned off, so they are probably not traffic that drives.
- Not known yet: whether they are parked cars set at a height the ground does not have, traffic kept there until it is needed, or cars that fell while the ground's collision was missing. Nor whether they cost drawing time while the ground hides them, which they would before the better culling.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Find what the cars are, traffic or part of the map, and at what height they stand | | agent | pending |
| 2 | See whether they are drawn while the ground hides them, and what that costs | | agent | pending |
| 3 | A fix spec, or a note that it is the game's to fix | | agent | pending |
