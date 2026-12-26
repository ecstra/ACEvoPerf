---
name: TODO-036-keep-the-sun-s-shadows-of-things-that-stand-still
kind: todo
description: the game draws all three pictures of the sun's shadows anew in every frame, though next to everything in them stands still and they always cover the same width, so drawing one of them a frame would save half a millisecond or more
updated: 2026-12-26
links: [docs/research/what-is-left-after-the-hidden-triangles.md, plans/free-roam-at-80-fps.md, docs/research/replacing-render-steps.md]
author: ecstra
editor: ecstra
status: open
by: agent
area: render
born: 2026-12-26
---

## What

The game draws three pictures of the sun's shadows in every frame, 1.29 ms in the forest and 1.00 in traffic at 1,387 MHz, and in the lab nearly all in them stands still. Each always covers the same width, so an old one stays right with the matrix it was drawn with. The mod would have the game draw one of the three anew in each frame, in turn, and draw what moves into a copy in every frame. By estimate that saves 0.5 to 0.65 ms of a drive's frame.

Read before a spec is written.

- Whether what moves is recorded apart from what stands still, the two kinds of pass 6 and 7.
- Where the lighting takes a picture's matrix from, so an old picture keeps its own.
- What the leaves' shadows look like where they sway 20 times a second and not 70.
- What makes all three stale at once, a jump of the camera, a change of the time of day or of the settings.

## Done when

- A spec answers "Is this the best method?" and the owner has acked it.
- His drive shows the shadows' steps on the card shorter in the turns, and no shadow that jumps, trails or is missing.
