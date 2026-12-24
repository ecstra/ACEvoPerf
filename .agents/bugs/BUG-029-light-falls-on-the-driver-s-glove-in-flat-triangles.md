---
name: BUG-029-light-falls-on-the-driver-s-glove-in-flat-triangles
kind: bug
description: from the driver's seat the light on the driver's glove and sleeve breaks into flat triangles, with and without the rule for the car's hidden detail
updated: 2026-12-24
links: [build-specs/BUILD-029-detail-of-the-player-s-car-that-nobody-sees-gives-its-room-to-the-world.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-24
---

## Problem

The owner on 2026-12-24 at 22:02, sitting in the car in free roam. "light on gloves look wierd... idk if it was happening before as well or not..." At 22:07, with the version before. "Just as wierd."

## Evidence

- Two pictures in session `car-1-20261224`, `glove-light.webp` with BUILD-029 and `glove-light-before.webp` with the player build of 2e92de3, which has not got it. In the second the light on the wrist beside the red stripe breaks into flat triangles.
- The glove's textures are sharp in both, so it is not their detail.
- Not looked at without the mod.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | A picture from the same seat without the mod, which says whether it is the game's own | | agent | pending |
| 2 | Where the mod has a part in it, a run with its fixes left out one by one | | agent | pending |

