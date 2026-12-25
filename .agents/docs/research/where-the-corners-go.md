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
- **How far a corner goes**, read from the program. At most the wind's strength times the material's `Wind_Intensity`, times 1 plus twice the gusts' strength, times 1.48 of the corner's sway and 0.25 of its flutter. Strength and gusts were 0.2 and 0.1 in the village and both forests and 1.0 and 1.0 in the rain, so there it goes 12 times as far.
- In the rain 15 cm lost 2,260 texels, 40 cm 1,056 and 1 m none.
- **Much room costs little**, since what is wasted stands where no wind blows. The 50 fps forest wins 3.6 ms with 5 cm, 3.2 with 40 cm, 3.0 with 1 m and 2.9 with 2 m. The rain wins 0.7 with 1 m and with 2 m.

## The check of single triangles, tried

`logs/lab/sh/filter.hlsl`. Between the depth pass and the main pass a compute shader puts each triangle of things in many places at its place, asks this frame's own depth whether any of it may show, and writes the ones that may into a list of its own, which the main pass draws in place of the model's.

| Frame | Frame time off and on, in pairs | Main pass, ms | Saved |
|---|---|---|---|
| Village | 16.5 to 15.5, or 18.3 to 17.3 | 1.0 less | 1.0 ms |
| Rain | 17.0 to 16.1 | 0.9 less | 0.9 ms |
| Cockpit | 11.5 to 11.2 | 0.3 less | 0.3 ms |

| Forest where the owner had 50 fps, standing | 19.6 to 16.2 | 3.4 less | 3.4 ms, 8 pairs of 8 |
| Forest with traffic at 215 km/h | 16.7 to 14.7 | not split | 2.0 ms, 8 pairs of 8 |

- The two forests are captures of 2026-12-25 with every fix of the mod in them, the real heights of the ground too. In the first the main pass runs 14.0 million corners for 1.18 million pixels and the depth pass before it 14.8 million. 13 of 100 triangles may show, and of the 3.0 million beyond 250 m 1 of 100.
- **The picture is the same** in the village, the traffic, the cockpit and the 50 fps forest, by an eye's measure, a tenth of a texel's brightest channel. The forest differs in 9 of 1.17 million texels, 7 of them in the picture's last column, which is not explained yet.
- **What went wrong on the way.** A model of 30 triangles that stood 965 times had more commands than the 512 the draft had room for, so some of its flowers were gone, and models of under 64 triangles are left as they are since. A few models have their indices in 32 bits. And in the rain 2,260 texels were lost to the wind, below.
- All at 1,387 MHz. The card runs at 1,650 to 1,700 in the game, so some 0.8 ms are left of the village's 1.0.
- The main pass shades 1,029,122 pixels in the village with and without it. Depth and colour differ no more than two runs without it do. The mirror differs in 284 of 589,824 texels, which two runs without it do as well now and then.
- The check itself takes 1.0 ms of work in the village, most of it beside the drawing of the mirrors, so the frame does not wait for it. It is a first draft, with a call for each of 1,200 draws where most are empty.
- It leaves out the ground, the things that stand once and the cars that drive, 3.6 of the 5.3 million corners that remain.

## The check as it ships, tried

`crates/acevo-visible-triangles/src/check.hlsl` in the lab, fed by the addresses the game draws with, `logs/lab/ship.inl`, `shipsame.sh` for the pictures and `shiptoggle.sh` for the time. 2026-12-25, 23:10 to 23:26.

| Frame | Saved, in turns, at 1,387 MHz | Triangles looked at and kept | Most commands of a draw |
|---|---|---|---|
| Forest of 50 fps | 3.5 ms, 5 pairs of 5 | 3.2 million, 0.69 | 452 |
| Forest with traffic at speed | 1.9 ms, 5 of 5 | 2.1 million, 0.69 | 563 |
| Rain, with 2.25 m of room for its wind | 0.3 ms, 5 of 5 | 1.4 million, 0.69 | 360 |
| Village | not timed again | 1.3 million, 0.42 | 242 |

- **The pictures are the same.** 2, 3 and 115 texels an eye could tell apart in the forest, the traffic and the village, where two runs without it gave 0, 28 and 130. The two of the forest change place from run to run. Where two leaves lie at one depth the last one drawn wins, and the order changes. The rain has two states of its own, and a run with the check fell into the same as three without it, 52 texels apart. The lost column of the draft came from the shift of the picture the game makes for its smoothing, which the culling's matrix leaves out.
- **Where there is no room the game's own draw comes back.** With the list too short on purpose all 745 draws went whole, and not one texel differed.
- Pieces of 256 triangles are the best of 128, 256, 512 and 1,024, with 3.45, 3.54, 3.07 and 2.63 ms.
- 640 commands a draw, 2 million words of corners and the depth's levels take 26 MB at 1,443 by 812.
- **Traps.** The arguments of an indirect dispatch have to stand in the order of the root signature. After it the addresses it set are gone, and a read of one takes the device down. The game's matrices take a place as a row vector. The places of the things are table 20 of the pass, 4 behind the start of the textures' table, and table 3 has the lights.

## Where the game could be asked

- All indirect draws go through one function of the game's, `0x207D4E0`, with the only call of `ExecuteIndirect` in its renderer at `0x207D509`. The index buffer is set in one place, `0x20885C8`, and the vertex buffers in one, `0x2088ABF`. Read from the 0.10.2 exe.
- The recording of a pass, `0x1FEEB00`, is told the pass's kind at the pass's start. The main pass is kind 10, the depth passes 0 and 1, the mirrors 2 and 3, the probe 4, the sun's shadows 6 and 7, the picture for textures 17. The draws of kind 10 are the ones of 0 and 1 together, 11.05 million in the counted walk against 5.04 and 6.02. A draw holds one command, in 1 of 5,000 two.
- **The pass brings all the check needs along.** Its seventh value points to the card's addresses of `frameData`, with the wind, and of `renderPassData`, with the matrices the corners are placed by, and to the table of the things' places. `depthBindlessIndex` at 1,440 in `frameData` counts into the table of the game's textures and gives `depthResolveTarget`, this frame's depth, copied before the mirrors are drawn. Read in the 50 fps capture.
- All 65 command lists of a frame go to the card in one call, with the four of the main pass behind those of the depth and the mirrors, so a list of the mod's own fits between.
