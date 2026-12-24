---
name: BUG-017-things-show-in-the-wrong-place-and-shape-after-a-jump-then-pop-right
kind: bug
description: in a free roam replay the ground, the road and the buildings first show in the wrong place or shape, though sharp, and then pop to where they belong
updated: 2026-12-24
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

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Read which memory holds an object's place and mesh, and how long the game keeps it after the object goes | BUG-015 | agent | done |
| 2 | Pictures of every frame after one jump, with the fixes and without, once the testbench can take them | BUILD-022 | agent | done |
| 3 | A cause, then a fix spec or a note that it is the game's to fix | | agent | pending |
| 4 | Pictures of the frames after one jump, with the fixes and without, once the comparison keeps pictures (BUILD-024) | | agent | pending |
