---
name: TODO-025-quality-of-life-fixes-kept-for-later
kind: todo
description: small faults of the game itself that cost no frames and that the owner wants fixed once the frame rate and the world are done
updated: 2026-12-25
links: [bugs/BUG-013-some-traffic-cars-slide-with-still-wheels-and-vanish-after-a-crash.md, bugs/BUG-033-knocked-over-things-fall-through-the-ground.md]
author: ecstra
editor: ecstra
status: open
by: owner
area: render
born: 2026-12-25
---

## What

The owner on 2026-12-25 at 12:25 of the traffic cars he touches, "Perhaps we can fix it after all? just marked as QoL?" So faults like that stand here and wait until the bigger work is done.

- **Touched traffic cars** are thrown up a little and then sink to their belly, since their solid shape has no wheels. The cause is known and the idea for a fix stands in BUG-013.
- **Banners and grass that are knocked over** fall through the ground, BUG-033. The cause is not known.
- **The road that is gone on the way back to the car.** The owner on 2026-12-25 at 22:40, "when i go on foot far away and come back, the road is gone (it comes back after a few frames, this is like our replay jumping test)". The mesh streamer lets the roads around the car go while the camera is away, TODO-027. Keeping the detail around the player's own car, wherever the camera is, would cure it here, and not in a replay.
- **Running on foot as a toggle.** The owner on 2026-12-25 at 22:29, "map run to r3 (toggle, not hold)". The game's settings only know a button that is held. The walking camera asks once a frame whether `InputAction_Camera_Walk_Run`, 436, is down, the call at `0x1DE96FD`, so the mod could answer there. Until then it is R3 held, by `logs/tools/padrun.py`.

## Done when

Each one here is fixed and seen working by the owner, or taken off the list on his word.
