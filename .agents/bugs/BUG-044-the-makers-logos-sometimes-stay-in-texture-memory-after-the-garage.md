---
name: BUG-044-the-makers-logos-sometimes-stay-in-texture-memory-after-the-garage
kind: bug
description: after a visit to the vehicle picker some 134 MB of car makers' logos can stay with the menu's engine for the rest of the drive, so the world has that much less for its textures
updated: 2026-12-26
links: [bugs/BUG-043-the-logos-of-the-car-makers-take-three-to-four-seconds-to-show-in-a-garage.md, docs/systems/ui-engine.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: memory
reported: 2026-12-26
---

## Problem

After a garage the world can go without some 134 MB of the texture pool for the rest of the drive, beside the car pictures of BUG-042.

## Evidence

- `logs/garage-2-20261226`, `acevo_menu_pictures.csv`. The 25 logos came at 18:05:58, and as the garage was left at 18:06:06 the pictures handed to the menu's engine still held 2,496 tiles. In the drive they held 4,250 to 4,300 where 1,564 are usual, and 3,100 to 3,250 after the second garage. The world had 656 to 679 MB in place of some 900.
- The engine counts none of them as unused, so it takes them for used.
- `logs/garage-1-20261226` has a visit without it. The pictures fell from 28 to 2 as the makers' page was left at 17:45:34.

## Cause

Not known. One idea is that the page is left while it still holds them, and the script of the page never lets go. The menu's code is readable, `uiresources\js\components.js` in the package.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Read in the menu's code how the page of the makers is left in the two visits | | agent | pending |
| 2 | See whether the engine's own `ClearCachedUnusedImages` or the page's end lets them go | | agent | pending |

