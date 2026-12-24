---
name: BUG-025-a-see-through-green-shape-stands-over-a-parked-car-at-a-petrol-station
kind: bug
description: in free roam a bright green see through box with wheels stands around a parked car at the petrol station with the yellow sign, in every run with and without the fixes
updated: 2026-12-24
links: [bugs/BUG-018-cars-stand-under-the-ground-in-free-roam.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-24
---

## Problem

At 4:30 of the bench's replay a bright green, see through shape stands around a parked car, on the right behind the pumps of the petrol station with the yellow sign.

## Evidence

- It is in the pictures `0270000.bmp` of four passes, `pass-1-every-fix-20261224`, `pass-2-no-fixes-20261224`, `order-3-20261224` and `pieces-1-20261224`, the same in each. Side by side in `logs/pieces-1-20261224/green-shape-over-a-parked-car.png`.
- So none of the fixes makes it. The shape is a box around the car with wheels of its own, which looks like a car's outline for crashes. That is a guess.
- 2026-12-24, 18:53, the owner says it stands at every petrol station. "Might just be the pump plastic."
- **Most likely the game's own mark for where to refuel, and so no bug.** The package has a `refueling_indication.scene` in `common_assets\meshes\props\misc\refueling`, with a base, its sides and a floating picture named `fuel_logo`, the first two drawn see through. That replaces the guess above. Not seen up close yet, and the colour was not read from its textures.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Find the model and its material at that place in the map's files | | agent | pending |
| 2 | A fix, or a note that it is the game's to fix | | agent | pending |

