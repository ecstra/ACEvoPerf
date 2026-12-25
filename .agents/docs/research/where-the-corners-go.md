---
name: where-the-corners-go
kind: doc
description: what the card spends the two drawing steps on in three captured frames, which triangles never reach the screen, and what a check of single triangles wins there, measured on 2026-12-25
updated: 2026-12-25
links: [plans/free-roam-at-80-fps.md, docs/ops/the-bench.md]
author: ecstra
editor: ecstra
---

# Where the corners go

Read on 2026-12-25 from three captured frames of free roam, a village in the chase view, the cockpit at speed and rain, with the mod's own hiding of objects on. The mod's real heights of the ground are not in it, since the bench cannot play them, so the ground counts for more here than in the game.

## How it was read

- `logs/lab/<frame>` holds a copy of the bench's program that counts what each draw does, how many corners it runs, how many triangles and how many pixels it shades, and saves the models, the places and the depth it used. `logs/lab/run.sh` plays it, `labsum.py` sums it by pass, `kinds.py` by kind of thing and `sim2.py` works out which triangles may show.
- **A time from two runs of the program is worth nothing.** Two runs of one program differed by 1.4 ms. `toggle.sh` switches the check on and off in turns within one run, with the card's clock held at 1,387 MHz. Even then the frame has two states about 1.8 ms apart, so pairs are compared and not averages.

## What it shows

- The main pass shades about 1.0 to 1.2 million pixels in each frame and runs 4.1 to 8.3 million corners for them. In the village two thirds of its time is corners, about 0.3 ms a million, and a quarter is pixels.
- 84 of 100 corners there belong to draws with at most one pixel for 20 triangles, and 27 of 100 to draws without a single pixel. In the rain it is 61 and 16.
- By kind, in millions of corners of the village's main pass. Trees and bushes 3.0, ground 1.7, houses and props that stand once 1.1, grass 1.0, cars that drive 0.8, parked cars 0.5, houses and props in many places 0.2.
- One kind of spruce draws 191,734 triangles for 658 pixels.
- **Things that stand once are never hidden behind others.** 393 of the 472 draws of such houses and props shade no pixel, 0.8 million corners. The game tests only what it draws in many places.
- **A second test of whole objects wins next to nothing.** Against this frame's own depth, with no margin and the finest level, it takes 8 of 100 corners from the main pass. So step 5 of the plan `free-roam-at-80-fps` is not worth building for speed. The waste is within things of which a little shows.
- Of the triangles of things in many places 19 of 100 may show in the village, 17 in the cockpit and 29 in the rain. In pieces of 64 triangles it is 61 of 100 in the village, so pieces are too coarse.

## The wind

- The trees' vertex program moves a corner by the wind, and the wind fades out between 200 and 250 m from the camera, `windFadeEnd` and `windFadeInvRange` in `frameData`.
- A check that does not know the wind has to allow for it. With 15 cm up to 250 m and nothing beyond, 32 of 100 triangles are left in the village where 19 are with none.

## The check of single triangles, tried

`logs/lab/sh/filter.hlsl`. Between the depth pass and the main pass a compute shader puts each triangle of things in many places at its place, asks this frame's own depth whether any of it may show, and writes the ones that may into a list of its own, which the main pass draws in place of the model's.

| Frame | Frame time off and on, in pairs | Main pass, ms | Saved |
|---|---|---|---|
| Village | 16.5 to 15.5, or 18.3 to 17.3 | 1.0 less | 1.0 ms |
| Rain | 17.0 to 16.1 | 0.9 less | 0.9 ms |
| Cockpit | 11.5 to 11.2 | 0.3 less | 0.3 ms |

- All at 1,387 MHz. The card runs at 1,650 to 1,700 in the game, so some 0.8 ms are left of the village's 1.0.
- The main pass shades 1,029,122 pixels in the village with and without it. Depth and colour differ no more than two runs without it do. The mirror differs in 284 of 589,824 texels, which two runs without it do as well now and then.
- The check itself takes 1.0 ms of work in the village, most of it beside the drawing of the mirrors, so the frame does not wait for it. It is a first draft, with a call for each of 1,200 draws where most are empty.
- It leaves out the ground, the things that stand once and the cars that drive, 3.6 of the 5.3 million corners that remain.

## Where the game could be asked

- All indirect draws go through one function of the game's, `0x207D4E0`, with the only call of `ExecuteIndirect` in its renderer at `0x207D509`. The index buffer is set in one place, `0x20885C8`, and the vertex buffers in one, `0x2088ABF`. Read from the 0.10.2 exe.
- All 65 command lists of a frame go to the card in one call, with the four of the main pass behind those of the depth and the mirrors, so a list of the mod's own fits between.
