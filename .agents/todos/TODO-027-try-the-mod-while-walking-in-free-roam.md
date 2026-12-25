---
name: TODO-027-try-the-mod-while-walking-in-free-roam
kind: todo
description: in free roam the player can leave the car and walk, and none of the mod's fixes has been tried with a camera that is on foot
updated: 2026-12-25
links: [plans/free-roam-at-80-fps.md]
author: ecstra
editor: ecstra
status: open
by: owner
area: foundation
born: 2026-12-25
---

## What

The owner on 2026-12-25 at 21:59. "I completely forgot. IN free roam, you can get out of the car and walk. We have never tried walking. Should we?" The answer was yes, in the same session as the forest capture for BUILD-043. What to look at first.

- The ground that loads in blocks near the car, BUILD-021. Whether it follows the camera or the car once the player walks away from it.
- The car and the camera shown at the frame's own moment, BUILD-035 and BUILD-038, with a camera that hangs on no car.
- The rule of our hiding of objects for the car the camera sits in, BUILD-016.
- The order of textures, BUILD-025 and BUILD-029, with a wall or a leaf right before the eyes, and the car's own detail as one walks around it.
- Traffic that comes near again, BUILD-036.
- The frame rate on foot in a village and in a forest.

## Done when

A launch on foot is recorded, its log is read for each of these, and what was wrong is filed.
