---
name: TODO-027-try-the-mod-while-walking-in-free-roam
kind: todo
description: in free roam the player can leave the car and walk, and none of the mod's fixes has been tried with a camera that is on foot
updated: 2026-12-26
links: [plans/free-roam-at-80-fps.md]
author: ecstra
editor: ecstra
status: done
by: owner
area: foundation
born: 2026-12-25
done: 2026-12-25
---

## What

The owner on 2026-12-25 at 21:59. "I completely forgot. IN free roam, you can get out of the car and walk. We have never tried walking. Should we?" The answer was yes, in the same session as the forest capture for BUILD-043. What to look at first.

- The ground that loads in blocks near the car, BUILD-021. Whether it follows the camera or the car once the player walks away from it.
- The car and the camera shown at the frame's own moment, BUILD-035 and BUILD-038, with a camera that hangs on no car.
- The rule of our hiding of objects for the car the camera sits in, BUILD-016.
- The order of textures, BUILD-025 and BUILD-029, with a wall or a leaf right before the eyes, and the car's own detail as one walks around it.
- Traffic that comes near again, BUILD-036.
- The frame rate on foot in a village and in a forest.

## What the walk showed

2026-12-25, 22:32 to 22:40, `logs/walk-3-20261225`, development build 9b80807, four walks of 0.5 to 1.7 minutes and four ways back to the car. The walks before it were cut short by the controls.

- **The ground follows the camera.** All 100 of the finest pieces were there in every reading on foot, and nothing was refused.
- **Blurry walls and doors are the game's own files.** Of what was on the screen on foot, 71 of 100 had its finest detail and was still stretched over two pixels or more, and 0.8 of 100 had finer detail to come. On foot one stands closer than the pictures were made for. Nothing to fix in the streaming.
- **The colours on the paving are the game's own.** Ground beside houses is a model with a small colour picture of its own that is a photo from the air, `house_2_5_terrain.texture` with 512 texels for the whole plot. The bushes and roofs of the photo lie as green, orange and white patches on the flat ground. `bc1.py` in the scratchpad showed it.
- **The road is gone for some frames on the way back to the car.** The mesh streamer lets the roads around the car go to their coarsest while the camera is away, and that lies below the ground, BUG-004. On the four ways back 74, 47, 31 and 8 road pieces got finer within a second. It is what a jump in a replay does, BUG-017, and stands in TODO-025.
- He saw no shaking, nothing that vanished up close and named no fault of the car, and walked right into houses, which have no walls for the player.
- 72 to 89 fps in his screenshots.
- Walking is `InputAction_Camera_Walk`, 407, F9 on the keyboard. The gamepad got it by `logs/tools/padmap.py` and the scripts beside it, d-pad down to get out, RB for the car since 2026-12-26, the sticks to move and look and LB held to run. RB had that action from the game itself, and `padrb.py` took the copy off the d-pad's up.

## Done when

A launch on foot is recorded, its log is read for each of these, and what was wrong is filed.
