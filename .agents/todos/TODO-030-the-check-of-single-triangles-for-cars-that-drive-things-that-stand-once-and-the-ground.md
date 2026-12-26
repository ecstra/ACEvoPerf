---
name: TODO-030-the-check-of-single-triangles-for-cars-that-drive-things-that-stand-once-and-the-ground
kind: todo
description: the check that leaves hidden triangles out takes only things drawn in many places, so the cars that drive, single houses and the ground still go to the card whole
updated: 2026-12-26
links: [build-specs/BUILD-043-only-triangles-that-can-show-go-through-the-main-drawing-step.md]
author: ecstra
editor: ecstra
status: open
by: agent
area: render
born: 2026-12-26
---

## What

The two looks of BUILD-044 take what the game draws in many places at once, the trees, the grass, the parked cars and the props. What it draws one by one goes to the card whole, and so do the cars that drive and the ground. This was step 7 of BUILD-043.

Counted in the 50 fps forest with the looks on, the roads still run 1.42 million corners of the main pass's 6.31, though most of them are taken by the looks already, the cars that drive 0.76 and everything that stands once about 0.15. In the depth pass of what moves the cars run 1.52 of 5.07 million.

- Read first why a car that drives is not taken, whether by its draw, its 32 bit indices or its corners that move with bones.
- Then weigh each kind by what it costs with the looks on, on a frame full of traffic and on one of the village.

## Done when

- Each kind is taken by the looks or closed with the numbers that say it wins nothing.
