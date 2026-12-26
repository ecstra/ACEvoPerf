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

Timed in the 50 fps forest with the looks on, at 1,387 MHz, `docs/research/where-the-corners-go.md`.

- **The owner's car comes first**, since it is there in every frame. One draw of 290,000 triangles shows 1,027 pixels in the main pass, and a second one of 107,000 shows 49,000. The corners of the two cost some 0.35 ms there and are drawn twice more in the depth pass of what moves, where all of the car's costs 0.28.
- **The ground is not worth it.** Its one draw costs 0.93 ms in the main pass, and only 0.10 of that is corners.
- What stands once is 0.15 million corners in all, next to nothing.
- 17 draws have 32 bit indices, and taking them changed no time the lab can tell.

Read of the car on 2026-12-26. Each part is a plain draw with an index count and no command of the card's, its indices have 32 bits, and its corners are 60 bytes with four bones and their weights. The vertex shader reads the bones from a buffer of matrices and the car's place from `objectData`, so the check has to do the same. The part next to nobody sees is drawn with its front faces left out.

- Read the rest of the vertex shader, what the bones hold and where the game sets both.
- Try it in the lab first, on this frame and on the one in traffic.

## Done when

- Each kind is taken by the looks or closed with the numbers that say it wins nothing.
