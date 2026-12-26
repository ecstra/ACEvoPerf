---
name: BUG-043-the-logos-of-the-car-makers-take-three-to-four-seconds-to-show-in-a-garage
kind: bug
description: opening the vehicle picker in a garage of free roam shows the makers' logos three to four seconds late, since they wait for room in a texture pool that is full
updated: 2026-12-26
links: [bugs/BUG-042-the-vehicle-picker-in-a-free-roam-garage-keeps-283-mb-of-the-texture-pool-until-the-game-is-quit.md, docs/systems/ui-engine.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: memory
reported: 2026-12-26
---

## Problem

In the vehicle picker of a free roam garage the page of the car makers stays without its logos for some seconds. The owner on 2026-12-26 at 17:50, with a picture of the page complete, "The logos did take a while to load but they loaded."

## Evidence

- `logs/garage-1-20261226`, `acevo_menu_pictures.csv`. At 17:45:20.2 27 pictures begin to wait and the last comes at 17:45:23.5, 3.3 s. The page opened again at 17:45:26.3 takes 2.8 s, and in another garage at 17:49:54.0 it takes 4.3 s.
- The pool is full all that time, 19,584 of 19,584 tiles, and the loads find no tile in 141,000 to 331,000 passes.
- `logs/garage-3-20261226`, 18:20:58.2 to 18:21:01.6, 3.4 s, and the owner at 18:22, "the car loading still takes time (icons)".
- The first of the three came before the mod had emptied the store of car pictures at all in that drive, so BUILD-050 is not the reason.

## Cause

Not proven. The picker takes 283 MB for the car pictures and the 26 logos another 139 to 149, some 5 MB each. Both have to wait until the streamer has taken that room from the world's textures, which it does once a second and in steps.

Whether the game shows the same without the mod is not known.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Read in the recording what the streamer gives up in each pass while the logos wait | | agent | pending |
| 2 | See whether the pictures of the menu could go before the world's, or the room be made in one pass | | agent | pending |

