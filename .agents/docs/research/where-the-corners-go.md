---
name: where-the-corners-go
kind: doc
description: what the card spends the two drawing steps on in three captured frames, which triangles never reach the screen, and what a check of single triangles wins there, measured on 2026-12-25
updated: 2026-12-26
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

`crates/acevo-visible-triangles/src/check.hlsl` in the lab, fed by the addresses the game draws with, `logs/lab/ship.inl`, `shipsame.sh` for the pictures and `shiptoggle.sh` for the time. 2026-12-26, 00:01, with room for every draw.

| Frame | Saved, in turns, at 1,387 MHz | Draws the check takes, and with something to show | Commands in all and the most of one draw |
|---|---|---|---|
| Forest of 50 fps | 3.1 ms, 6 pairs of 6 | 1,042 and 180 | 5,522 and 416 |
| Forest with traffic at speed | 1.9 ms, 5 of 5 | 420 and 165 | 5,454 and 563 |
| Village | 1.4 ms, 5 of 5 | 1,228 and 159 | 3,053 and 242 |
| Rain, with 2.25 m of room for its wind | 0.4 ms, 4 of 5 | 1,182 and 176 | 4,569 and 360 |

In the forest the check looks at 3.7 million triangles and keeps 0.8.

- **Each model gets the room it needed lately.** An indirect draw needs its room set aside before the card knows how much it takes. The same 640 commands for each of 819 draws took 16 MB, left the rest of the draws unchecked and cost the forest a fifth of a millisecond to half of one. So the mod reads back what each draw asked for and sets half as much again aside for its model, 48 commands at least. All draws fit into 8 MB, and one that suddenly needs more is the game's own for the few frames until that is known.
- **The pictures are the same.** 2, 3 and 150 texels an eye could tell apart in the forest, the traffic and the village, where two runs without it gave 0, 28 and 55 to 130. The two of the forest change place from run to run. Where two leaves lie at one depth the last one drawn wins, and the order changes. The rain has two states of its own, and a run with the check fell into the same as three without it, 52 texels apart. The lost column of the draft came from the shift of the picture the game makes for its smoothing, which the culling's matrix leaves out.
- **Where there is no room the game's own draw comes back.** With the list too short on purpose all 745 draws went whole, and not one texel differed.
- Pieces of 256 triangles are the best of 128, 256, 512 and 1,024, with 3.45, 3.54, 3.07 and 2.63 ms.
- The commands, 2 million words of corners and the counts take 16 MB, and the depth's levels 3 MB at 1,443 by 812, 11 at 2,560 by 1,440 and 22 at 3,840 by 2,160.
- **Where it steps aside.** `msaaSampleCount` at 620 of `renderPassData` is above 1 with the game's MSAA on, and `singlePassStereoPS` at 2,032 is not nought where both eyes of a headset are drawn at once. Then the check marked every draw as the game's own, until BUILD-052 taught it both on 2026-12-26. Both read 1 and 0 in the captures.
- **Linux.** vkd3d-proton takes a dispatch that changes root arguments only where the driver has device generated commands, and skips it silently on others, `d3d12_command_signature_create` and `d3d12_command_list_ExecuteIndirect` in its `command.c` of 2026-12-25. The game's own trees need the same, since their commands set two constants. Where the work was skipped the check finds nothing looked at and gives all draws back, and the mod turns it off with one line.
- **Traps.** The arguments of an indirect dispatch have to stand in the order of the root signature. After it the addresses it set are gone, and a read of one takes the device down. The game's matrices take a place as a row vector. The places of the things are table 20 of the pass, 4 behind the start of the textures' table, and table 3 has the lights.

## In the game

The owner's drive of 2026-12-26, 08:45 to 08:50, `logs/triangles-1-20261226`, test build 6608062, free roam through the forest, the check off and on every 4 s for 132 s. The card was the limit in 96% of the frames.

| | Off | On |
|---|---|---|
| Frame rate | 58.3 fps | 62.6 fps |
| 1% low | 48 fps | 51 fps |
| The card's work a frame | 17.14 ms | 15.99 ms |
| Main pass | 5.58 ms | 3.64 ms |
| The check itself | | 0.73 ms |
| Models before it, the depth pass and the shadows | 4.11 ms | 4.14 ms |

- Held against the turns beside it, a turn with the check took 1.19 ms less of the card, in 31 of 31, and up to 1.97 at the slowest places, 53 to 59 fps. Two halves of an old drive with nothing changed differ by 0.24 ms this way.
- The owner saw no difference in the picture.
- In 11,614 frames the check looked at 2.15 million triangles each and left out 71 of 100. 3,534 draws in 2,798 frames had no room yet and were drawn whole. A frame asked for 1.6 million of the 2.1 million words for corners at most, which is too close for a heavier scene.
- The card reached 87 degrees from 08:49 on and went from 1,747 to between 1,665 and 1,710 MHz, its driver's own reason being the heat.
- What is left of the 16 ms are 4.1 for the models before the check, 3.6 for the main pass, 2.2 for DLSS and what follows it, 0.9 for fog and 0.7 for the check. `logs/tools/turns.py`, `turnsteps.py` and `beforeafter.py` read all this.

## In the game, with both looks

The owner's drive of 2026-12-26, 10:16 to 10:18, `logs/looks-1-20261226`, test build 8e3f913, free roam through the forest with turns of 4 s for 2 minutes. No crash, and nothing he noticed.

| | Off | On |
|---|---|---|
| Frame rate | 58.5 fps | 65.5 fps |
| 1% low | 44 fps | 51 fps |
| The card's work a frame | 17.09 ms | 15.28 ms |
| Main lists | 5.33 ms | 3.58 ms |
| Depth lists, with the mod's second ones | 3.04 ms | 1.80 ms |
| The two looks | | 1.00 ms |
| Recording the depth and the main lists, all threads together | 3.49 ms | 5.10 ms |

- Held against the turns beside it, a turn with the looks took 1.70 ms less of the card, in 26 of 29, and up to 4.7 less at the slowest places, 51 fps without and 65 to 68 with. The check of the main pass alone had won 1.19 in the morning's drive.
- The recording's 1.6 ms more spread over about four threads, and the longest single stretch went from 1.67 to 1.65 ms. The card was the limit all the time.
- In 13,723 frames the card looked at 1.93 million triangles each. The guess drew 20 of 100, the second look added 15 and 63 were never drawn. 3,184 draws in 1,965 frames had no room and 1,816 of the main pass found none before them to go by. A frame asked for 2.87 million words of corners at most, more than the 2.62 it had room for.
- The card reached 87 degrees and went from 1,747 to 1,612 MHz, held back by its heat.

The replay of 307 s without traffic, 10:29 to 10:43 the same day, `logs/pairs-1-20261226`, test build 686a778, at 1,600 to 1,670 MHz.

- **The speed** over the whole replay went from 67.6 to 71.3 fps, 1% low 50 to 53, the card 1.12 ms less in 62 of 75 turns. The forest from 60 to 80 s went from 58.7 to 66.8 fps, 280 to 300 s from 61.1 to 70.4. The two looks and the second lists cost 1.35 ms and take 2.27 from the depth and the main lists.
- **The picture.** 153 moments, each kept twice with the looks and twice without. The camera drifted through the four, so no two are alike to the pixel. With each square of 32 pixels looked for near its place, a picture without is off by 3.05 of 255 from the ones with beside it and by 4.48 from the other one without. Eight places that stood out the most were looked at by eye, the forest's leaves among them, and nothing was missing in any.
- **The room for commands ran out.** A frame asked for 585,236 of 524,288, and on average three draws of the main pass a frame found none before them, since that one had got no place. Each draw got 48 commands for each look at least, in both passes. The guess gets 16 since, as a model that showed nothing in the frame before has nothing to guess.

## Two looks before the depth pass, tried

Tried in the lab on 2026-12-26, 08:55 to 09:11, `logs/lab/two.hlsl`, `ship.inl` and `echo.py`, whose second set of lists repeats the game's own. The guess reads the depth of the frame before out of the capture and the matrices `prevView` at 144 and `prevProjection` at 336 of `renderPassData`.

| Frame | Won on top of the check of the main pass, 1,387 MHz | Looked at, guessed, and added by the second look |
|---|---|---|
| Forest of 50 fps, 19.7 ms without any check | 16.1 to 13.1 ms, 6 pairs of 6 | 3.7 million, 0.48, 0.34 |
| Traffic at 215 km/h | 14.3 to 12.4 ms, 5 of 5 | 2.5 million, 0.42, 0.53 |
| Village | 15.9 to 14.6 ms, 5 of 5 | 1.6 million, 0.19, 0.47 |
| Rain | 16.4 to 15.3 ms, 4 of 5 | 1.6 million, 0.36, 0.54 |

- **The depth is the same to the bit** in the forest and in the traffic, with a guess of nothing and with a guess of everything too. 79 texels of the velocity differ, where two leaves lie at one depth and the last one drawn wins.
- The main pass tests for an equal depth and writes none, so what the depth pass misses is gone from the picture.
- The depth passes and the main pass draw the same models with the same things, the 1,093 draws of the still one and the 799 of the moving one being the 1,892 of the main one. They have commands of their own, so what the two looks find has to be carried over to the main pass by the first thing and the indices of each draw.
- **The check is the costly part.** With 3.7 million triangles one look takes about 1.4 ms at 1,387 MHz, and 1,042 draws of nothing cost less than the 0.2 ms such a run can tell. Two thirds of the pieces of 256 triangles have nothing to show.
- **The recording of a pass does all of it itself**, `0x1FEEB00`. It begins the list, sets the targets, the heaps and the views, draws and closes it, all through 14 small functions that take the game's holder of a list. The holder is an allocator at `+0`, the list at `+8` and a byte at `+0x10`, so one of the mod's own serves them as well. Two viewports for a headset stand behind the byte at `+0xB25` of the pass.
- What others measured, collected by a research round on the same day. Ubisoft's second look took 0.30 ms on an Xbox One and Nanite's 0.41 with its drawing. Triangle culling took Alan Wake 2's depth pass from 2.56 to 2.24 ms on an Xbox Series X. Indiana Jones and the Great Circle tests single triangles against the frame before's visible occluders and then draws the full depth. Nobody has written of it for leaves with cut outs.

## Two looks before the depth pass, as they ship, tried

`crates/acevo-visible-triangles/src/check.hlsl` in the lab with the room and the lists the mod has, `logs/lab/real.py`, `realtoggle.sh` for the time and `realsame.sh` for the pictures. 2026-12-26, 09:48 to 09:52. The main pass has no check of its own any more and draws what the two looks found.

| Frame | The game's own, 1,387 MHz | With both looks | Looked at, guessed, and added |
|---|---|---|---|
| Forest of 50 fps | 19.63 ms | 13.44 ms, 10 pairs of 10 | 3.69 million, 0.49, 0.31 |
| Traffic at 215 km/h | 16.55 ms | 12.85 ms, 10 of 10 | 2.47 million, 0.52, 0.42 |
| Village | 16.76 ms | 14.69 ms, 10 of 10 | 1.58 million, 0.22, 0.43 |
| Rain | 17.05 ms | 15.40 ms, 10 of 10 | 1.57 million, 0.42, 0.46 |

- **The depth is the same to the bit in all four**, in a second frame too, where the room is what the first one asked for. The colours differ no more than two runs without it do. 23 and 86 texels of the velocity differ in the forest and the rain, where two surfaces lie at one depth.
- **Every draw of the main pass found its like in the depth passes.** The two passes have the same things for a draw but list them in orders of their own, and only 1,093 of the forest's 1,892 pairs stand at a fixed distance in the list. So the shader adds up a mixed number of each thing and finds the pair by the sums, the indices and the part of the model.
- The most any of the four asked for was 1.4 million of 2.6 million words of corners, 126,000 of 524,000 words of notes and 351,000 of 524,000 commands set aside.
- **Only the pass of what moves knows the camera of the frame before.** `prevView` in the values of the still pass and of the main one is this frame's own view again. The guess needed it until BUILD-045.
- **A few draws have three buffers of corners**, the things in the third. They are left to the game, as before.
- **Traps.** The lab put the depth of the frame before back into its texture before each frame, which the game's own culling reads too, so 6,500 pixels seemed lost where only the culling had differed. An input that is bound in a list counts as read there, even where the shader never touches it, so the rows of the depth are bound only once they are filled.

## What the check costs, and a first look that reads nothing

In the lab on 2026-12-26, 10:50 to 11:45, at 1,387 MHz. The time of each list alone is steady to a hundredth, where the whole frame of the lab swings by 2 ms between two states of its own. So each list and each kind of draw is timed by itself, `logs/lab/partscmp.sh` and `bypipe.py`.

The forest of 50 fps, both looks as BUILD-044 has them, 0.89 and 0.90 ms, with one thing changed at a time.

| Changed | Guess and look, ms |
|---|---|
| Every group stops at once | 0.20 and 0.29 |
| The indices are read and no corners | 0.34 and 0.44 |
| The corners are read and nothing is worked out | 1.11 and 1.20 |
| All matrices folded into one | 0.95 and 0.90 |
| No depth is read | 1.17 and 1.27 |
| A small copy of the corners, 8 bytes each in place of 44 | 0.66 and 0.68 |

So a look pays for reading corners and for little else. BUILD-045 has the first look read none and go by what the second one saw in the frame before.

| Frame | Guess and look before, ms | With the memory | Saved |
|---|---|---|---|
| Forest of 50 fps | 0.89 and 0.88 | 0.25 and 1.01 | 0.51 |
| Traffic at 215 km/h | 0.65 and 0.65 | 0.21 and 0.76 | 0.33 |
| Village | 0.46 and 0.52 | 0.20 and 0.57 | 0.21 |
| Rain | 0.47 and 0.48 | 0.19 and 0.58 | 0.18 |

The depth is the same to the bit in all four, after eleven frames of each.

## What is left in the main pass

The same forest with both looks on, `bypipe.py`. The corners alone were timed with a picture of one pixel.

| Drawn | All of it, ms | Its corners alone, ms | Corners | Pixels |
|---|---|---|---|---|
| All of the main pass | 4.44 | 1.52 | 3.1 million | 1.18 million |
| Leaves | 1.32 | 0.43 | 1.47 million | 455,000 |
| The ground, one draw | 0.93 | 0.10 | 0.61 million | 245,000 |
| The owner's car, its larger part | 0.40 | 0.10 | 0.16 million | 49,000 |
| The owner's car, a part next to nobody sees | 0.22 | 0.25 | 0.40 million | 1,027 |
| Houses | 0.22 | 0.01 | 0.02 million | 139,000 |

- **The main pass is two thirds pixels now**, 2.9 of 4.4 ms, where it was mostly corners before the check.
- **Leaving out the ground's hidden triangles wins nothing**, 0.1 ms at the most, since its corners are cheap.
- Shaded once for 2 by 2 pixels the ground falls from 0.93 to 0.59 ms and the leaves from 1.32 to about 1.21, and 4 by 4 wins hardly more. So the leaves pay for each triangle being tiny and not for the pixels they cover.
- **The owner's car is there in every frame.** One draw of 290,000 triangles shows 1,027 pixels, and the depth pass of what moves draws it twice more. That is TODO-030.
- The depth pass of what moves shades 6.9 million pixels of leaves for a picture of 1.2 million, 0.77 of its 1.50 ms.

## Heat

In the owner's drive of 10:12 the card stood at 86 degrees for 113 of 212 busy seconds, and its driver held it at 1,642 MHz where it runs at 1,747 below that. In the replay of 10:29 it was 599 of 702 seconds at 1,612. That is 6 to 8 percent of its speed, about 0.9 ms of a frame in the forest. On a laptop the processor heats the same pipes, and how much of its work is idle waiting has not been measured.

## Where the game could be asked

- All indirect draws go through one function of the game's, `0x207D4E0`, with the only call of `ExecuteIndirect` in its renderer at `0x207D509`. The index buffer is set in one place, `0x20885C8`, and the vertex buffers in one, `0x2088ABF`. Read from the 0.10.2 exe.
- The recording of a pass, `0x1FEEB00`, is told the pass's kind at the pass's start. The main pass is kind 10, the depth passes 0 and 1, the mirrors 2 and 3, the probe 4, the sun's shadows 6 and 7, the picture for textures 17. The draws of kind 10 are the ones of 0 and 1 together, 11.05 million in the counted walk against 5.04 and 6.02. A draw holds one command, in 1 of 5,000 two.
- **The pass brings all the check needs along.** The recording's ninth value points to the card's addresses of `frameData`, with the wind, and of `renderPassData`, with the matrices the corners are placed by, and then to the table of the lights, which is no use here. The table of the things' places comes from a buffer of its own, `+0xD3B0` in what the renderer points to at `+0x28`, with the number of its entry at `+0x40`, `0x1FEF0AF` and `0x1EA5B4B`. `depthBindlessIndex` at 1,440 in `frameData` counts into the table of the game's textures and gives `depthResolveTarget`, this frame's depth, copied before the mirrors are drawn. Read in the 50 fps capture.
- All 65 command lists of a frame go to the card in one call, with the four of the main pass behind those of the depth and the mirrors, so a list of the mod's own fits between. That call is `0x207D0A0`, with the queue's holder and the start and end of pointers to holders of lists, each with Direct3D's list at `+8`.
- The heap of all tables is `+0x2D8` in what the renderer points to at `+0x28`, with the bytes of an entry at `+8`, the card's address of the first at `+0x18` and Direct3D's heap at `+0x20`. The textures start at the entry whose number stands at `+0xA9C8`, `0x1FEEF72` and `0x207FA30`.

## How the mod puts it in

- `acevo-hook` takes over the recording, the draws, that call and the 12 small functions that tell a list anything else, `pass_draws.rs`. `visible_triangles.rs` beside it follows a frame from its first list to the card, `flow.rs`, and draws nothing from the check's lists before one frame was followed the whole way, since lists that went past the mod would draw what a frame before left there.
- While the game records a stretch of a depth pass, all it tells its list is told to one of the mod's own too, but for the draws. A taken draw goes into the game's list with the number of commands the guess leaves, and into the mod's with the number the second look adds and once more as the game asked for it, whose number the check sets to nought or one.
- In the call that takes a frame's lists to the card the guess goes before the first of the depth passes, the second look and the mod's own lists behind the last of them, and the handing on before the main pass. A frame whose lists do not all go in one call, depth first, stops the check for good with one line.
- Behind the depth passes the game draws one more, kind 16, into a depth of its own with 16 bits a pixel. The check has no part in it. Each pass the check takes has to draw into the same texture as the others of its frame.
- The shaders are built by a thread of the mod's own, so the first frames are drawn as before.
- `visible_triangles/card.rs` and `recorder.rs` have all calls into Direct3D, `frame.rs` the draws on the game's own threads. The tests of `acevo-visible-triangles` run it with the real shaders on Windows' software card with Direct3D's own checks on, and one of them draws 20,000 random triangles pixel by pixel and finds each one in view among those the check keeps.
