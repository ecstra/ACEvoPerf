---
name: TODO-037-whole-things-behind-others-are-hidden-in-vr-and-on-three-screens-too
kind: todo
description: with more than one view the game hides nothing by the depth of the frame before, so the mod's own culling rests there and each view draws more than a single screen does
updated: 2026-12-26
links: [build-specs/BUILD-052-hidden-triangles-are-left-out-with-msaa-in-vr-and-on-several-screens.md, docs/systems/how-the-game-draws-several-views-and-smooths-edges.md]
author: ecstra
editor: ecstra
status: open
by: agent
area: render
born: 2026-12-26
---

## What

`0x1FA4CB1` turns the test for hidden things off where a frame has more than one view. The mod's shader for it, `acevo-culling`, then only asks whether a thing is inside of either picture. So by the rule on where every fix works that fix is unfinished in VR and on three screens.

The owner on 2026-12-26 at 21:23, of the VR view on his screen, "why was FPS so low? is it graphical bottleneck or vram (and is it solveable?)". In that run the card was busy for all of a frame at full clock, 28.7 ms with the hidden triangles left out and 32.2 without, and 4.2 of 5.1 GB of its memory were in use. The game's own thread would have allowed some 75 fps.

What it would win is not known. The check of single triangles already leaves out what a hidden thing would draw, so only its looking at them is saved, 2.4 million triangles for each eye, and the draws themselves.

## Done when

- It is measured or worked out what hiding whole things for each view would win, with the check of single triangles on.
- It is built, or closed with the numbers that say it wins too little.
