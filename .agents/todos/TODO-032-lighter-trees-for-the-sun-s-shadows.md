---
name: TODO-032-lighter-trees-for-the-sun-s-shadows
kind: todo
description: the sun's shadows draw up to 1.2 million triangles of trees into a picture of 1,024 by 1,024, so a form with fewer and larger leaves would save about half a millisecond in the forests
updated: 2026-12-26
links: [docs/research/what-is-left-after-the-hidden-triangles.md, build-specs/BUILD-046-the-ground-is-drawn-coarser-where-its-picture-is-small.md]
author: ecstra
editor: ecstra
status: open
by: agent
area: render
born: 2026-12-26
---

## What

In the 50 fps forest the trees take 0.74 of the 1.56 ms of the sun's shadows, at 1,387 MHz, and with a quarter of their triangles that falls by about 0.5. The shadow's picture has 1,024 by 1,024 places, far fewer than there are leaves.

- Leaves left out alone would thin the shadow. The ones that stay have to grow, by as much as their area is missed, after Cook and others 2007 and as SpeedTree does it. That needs corners of the mod's own, made on the player's machine from the game's models.
- **The leaves can be told apart.** Read on 2026-12-26 from the farther shadow of the 50 fps forest, `logs/lab/leaves.py`. The six models that matter have 1,650 to 4,770 triangles in 300 to 930 parts that do not touch, most of 3 to 5 triangles and none of over 14. Each is a twig with leaves, 0.9 to 1.4 m long, cut out close around its picture.
- It waits for BUG-038. The coarser ground, BUILD-046, won 0.36 ms in the lab and nothing in the game, since the card then waits longer for the processor.
- The nearer of the two shadow pictures shows single leaves on the road before the car. So try the farther one first, which is also the dearer.

## Done when

- The lab shows the time and how much darker or lighter the shadow gets, on the forest and the village.
- It is built and the owner sees no difference, or it is closed with the numbers.
