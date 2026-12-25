---
name: BUG-017-things-show-in-the-wrong-place-and-shape-after-a-jump-then-pop-right
kind: bug
description: in a free roam replay the ground, the road and the buildings first show in the wrong place or shape, though sharp, and then pop to where they belong
updated: 2026-12-25
links: [bugs/BUG-015-the-graphics-card-faults-while-the-game-drops-a-lot-at-once-and-the-game-ends.md, bugs/BUG-004-the-terrain-shows-through-the-road-in-free-roam.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-23
---

## Problem

In a free roam replay of the Eifel map the ground shows in the wrong place and then shifts to the right one. After it come the road and the buildings, sharp but in the wrong shape and place, and they pop to where they belong a moment later. Seen by the owner on 2026-12-23 while the replay was jumped about in, on 0.10.2 with the test build.

## Evidence

- The owner on 2026-12-23 at 20:59, in chat: "The replay is also revealing a lot. Like I can see the issue of ground appearing in the wrong place, then shifting to right place, then comes the road and buildings (appearing in wrong shape and place, but high-res) and then popping into its correct place, etc..."
- A blurry thing that turns sharp is a texture that comes late. A sharp thing in the wrong shape and place is something else, and it fits an object drawn for a moment with another object's data, its place or its mesh. That is a guess and nothing measured backs it yet.
- BUG-015, the graphics card fault, comes within about a second of such a jump, and a shader that reads with another object's data could cause both. That link is a guess too.
- BUG-004 holds the road that comes late with the ground below it always there, which is part of the same order of things.
- 2026-12-23, read in the game's code: the memory that holds where each object stands is handed out again one frame after an object goes, a frame sooner than textures and meshes. As far as read that is safe, since the new values land only after the last frame is drawn, and two copies to one place keep their order. BUG-015 holds the details. So the reading found no cause for this yet.
- Not yet known: whether it shows in a drive too, whether it shows with the fixes left out, and how many frames it lasts. A run of pictures from the replay would answer the last.
- 2026-12-25, 13:18, the owner puts it before the houses. "arent we doing the road and world fix first? (misplaced location and wrong shape finetuning itself?)" At 13:13, "whatever it is, we need to make sure its seamless and thats all that matters". So a fix counts once the change cannot be seen.
- **One cause that is certain, for the ground far away.** The game changes a piece of ground from one shape to the next finer one at once, with no blend, at about 160, 320 and 640 m, `docs/systems/the-free-roam-ground.md`. BUG-004 has how far the shapes differ and how much of the road the coarse ones cover.
- **Ruled out near the car, for the drive of 2026-12-25, 12:44 to 13:17.** In 315 readings of three rounds no ground coarser than the finest was drawn within 128 m, `logs/tools/ground1.py`. Roads were short of their detail in 13 of 450,398 readings and never for over a second, `roads1.py`. No car jumped at 50 m, BUILD-036.
- So three measured faults were found and two of them fixed, and the owner still sees things jump. What he sees has never been caught in pictures. A recording of the screen, saved the moment he sees it, holds it frame by frame, and the development build says what stood there.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Read which memory holds an object's place and mesh, and how long the game keeps it after the object goes | BUG-015 | agent | done |
| 2 | Pictures of every frame after one jump, with the fixes and without, once the testbench can take them | BUILD-022 | agent | done |
| 3 | A cause, then a fix spec or a note that it is the game's to fix | | agent | pending |
| 4 | Pictures of the frames after one jump, with the fixes and without, once the comparison keeps pictures (BUILD-024) | | agent | pending |
| 5 | A screen recording of the moment the owner sees something jump, read frame by frame with the development build's logs beside it | | agent | pending |
