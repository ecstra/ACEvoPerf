---
name: TODO-036-keep-the-sun-s-shadows-of-things-that-stand-still
kind: todo
description: the game draws all three pictures of the sun's shadows anew in every frame, though next to everything in them stands still and they always cover the same width, so drawing one of them a frame would save half a millisecond or more
updated: 2026-12-26
links: [docs/research/what-is-left-after-the-hidden-triangles.md, docs/systems/how-the-sun-s-shadows-are-drawn.md, build-specs/BUILD-051-the-sun-s-shadows-of-still-things-are-kept.md, plans/free-roam-at-80-fps.md, docs/research/replacing-render-steps.md]
author: ecstra
editor: ecstra
status: dropped
by: agent
area: render
born: 2026-12-26
done: 2026-12-26
---

## What

The game draws three pictures of the sun's shadows in every frame, 1.29 ms in the forest and 1.00 in traffic at 1,387 MHz, and in the lab nearly all in them stands still. Each always covers the same width, so an old one stays right with the matrix it was drawn with. The mod would have the game draw one of the three anew in each frame, in turn, and draw what moves into a copy in every frame. By estimate that saves 0.5 to 0.65 ms of a drive's frame.

All of it was read and tried in the lab on 2026-12-26 and stands in the page on how the sun's shadows are drawn. The way to do it is BUILD-051, which draws the near picture anew every third frame and the other two every sixth. Its estimate is 0.4 to 0.6 ms of a drive's frame.

Built and driven once on 2026-12-26 at 19:35, it won 0.29 ms, 70.8 to 72.3 fps. The owner had asked for a large gain or none, so it was dropped.

## Done when

- A spec answers "Is this the best method?" and the owner has acked it.
- His drive shows the shadows' steps on the card shorter in the turns, and no shadow that jumps, trails or is missing.
