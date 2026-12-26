---
name: BUG-042-the-vehicle-picker-in-a-free-roam-garage-keeps-283-mb-of-the-texture-pool-until-the-game-is-quit
kind: bug
description: opening the vehicle picker in a garage of free roam leaves the world 680 MB of textures in place of some 958 for the rest of the drive, since the game and the mod let go of the car pictures only before a world loads
updated: 2026-12-26
links: [bugs/BUG-022-the-car-selection-page-keeps-280-mb-of-texture-memory-for-the-rest-of-the-session.md, docs/systems/ui-engine.md]
author: ecstra
editor: ecstra
status: fixed
severity: bug
area: memory
reported: 2026-12-26
---

## Problem

In free roam a player can open the vehicle picker in a garage. From that moment the world has 680 MB of the texture pool to share out where it has some 958, to the end of the drive, so what is around the car stays less sharp than it could be. It is BUG-022 by another door. BUILD-030 has the game empty its store of car pictures before a world loads, and no world loads after the garage.

## Evidence

- `logs/mirrors-3-20261226`, the owner's own idea, his words of 17:34, "just to try, I opened vehicle picker. then did not switch. then free roam. then vehicle picker inside the freeroam since it allows in garagaes. See if that did anything".
- The picker of the main menu took 283 MB from 17:28:25 to 17:28:30, and the mod had 279 pictures let go of at 17:28:32, before free roam loaded, 271 MB back at once. So BUILD-030 works.
- The garage's picker opened at 17:29:19 and `kept_out` in `acevo_streamer.csv` rose by 4,534 tiles, 283 MB, within a quarter second. It never fell back. From 17:30:30 to 17:34:30 the textures outside the world's care held 544 MB, against 263 to 267 MB in the three drives of that day before it.
- Of the finer levels the world's textures asked for 69 of 100 were granted, against 78, 79 and 85 in those drives. The car and the road were not the same, so this is a hint and no measure.
- The second opening at 17:29:57 took nothing more, so it is one store that fills once.
- **The map does it too.** `logs/garage-1-20261226`, 17:46:14.9, the owner opens the map from the pause menu, the page asks for all car models, and 278 MB go within a quarter second. They stay as he drives on at 17:46:22. In `logs/ground-snap-1-20261225` the same happened at 12:13:53. The pause menu alone takes next to nothing, at most 17 MB within three seconds in the 88 other pauses of 38 sessions.
- The frame rate did not suffer, 73.5 fps over the drive.

## Cause

The store of thumbnails of `docs/systems/ui-engine.md`, filled as the picker asks for all models. The game empties it only as a session starts, and the mod only before a world loads. Neither happens between the garage and the drive. That it is the same store follows from the size and the moment and is not read in the garage's own code yet.

## Fix

BUILD-050, commits 16a8fc4 and d32f30c. The game empties its store of car pictures in the first frame after the driving screen has loaded, and the map gets none of them. In `logs/garage-3-20261226` the 283 MB went as the garage was left, and the two openings of the map loaded none.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Find where the garage's page hands back to the drive in the exe, and whether the picker's page asks for the pictures again at each opening | | agent | done |
| 2 | Have the game empty its store there too, with the same function on the same thread | | agent | done |

