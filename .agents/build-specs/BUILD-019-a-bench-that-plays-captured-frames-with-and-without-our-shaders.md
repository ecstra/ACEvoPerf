---
name: BUILD-019-a-bench-that-plays-captured-frames-with-and-without-our-shaders
kind: build-spec
description: one command turns a PIX capture into a program, plays it with the game's shaders and with ours, and lists every picture that changed and the time each took, with no launch of the game
updated: 2026-12-22
links: [todos/TODO-013-a-bench-that-plays-the-same-run-with-and-without-the-mod.md, build-specs/BUILD-016-our-own-culling-shader-stops-drawing-hidden-objects.md, docs/research/free-roam-frame-capture-2026-12-22.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/bench-for-captured-frames
born: 2026-12-22
done: 2026-12-22
---

## Goal

The first part of the owner's bench, TODO-013. A change to one of the mod's shaders is held against the game's own pictures on a set of captured frames, texel by texel, before the owner spends a launch on it. The owner said "Start the bench" on 2026-12-22.

## Behaviour

- `acevo-tools bench add CAPTURE NAME` makes a frame of the bench out of a PIX capture. It has PIX write the capture as a C++ program, puts the bench's player into it and builds it, all under `logs/bench/NAME/`, which git ignores.
- `acevo-tools bench run --swap SHADER=FILE [NAME...]` plays the named frames, or all of them, and prints a table for each. `SHADER` is the game's own name for a compute shader and `FILE` the compiled one to play in its place.
- Each frame is played from the capture five times, each in a fresh process and one frame long, since pictures drift by themselves over frames. Three times with the game's shaders, once with the swapped ones, and once with the game's shaders and nothing counted as hidden.
- Every texture the frame drew into or wrote is compared by the game's own name for it. The table lists the ones where the swapped run differs from the game's, with the texels that differ, the ones whose difference shows, and how many show between the game's own runs, which is the noise. The noise is the widest gap between two of the three, and the swapped run is held against the nearest of them. A difference shows where a channel moves by more than a tenth of the texel's brightest one. In a format that is not floating point every difference shows.
- A picture the game draws the same twice may not change in one texel. One with noise may show twice the noise and one texel in ten thousand.
- On the depth picture the table also counts lost texels, the ones that differ from the run with nothing hidden, for the game and for the swapped shaders. That is what popping in looks like on one frame.
- A sixth process plays the frame over and over, the game's shaders and the swapped ones in turn, and the table gives the median GPU time of each. The camera's step since the last frame counts for half a metre at most there.
- A replay that lacks ground the game had drawn is thrown out, and the frame fails with that reason.
- A frame fails where a picture differs by more than its noise allows or where the swapped shaders lose more texels than the game does. The command names the frames that failed and ends with an error.
- A frame whose player is older than the tool's is built again before it plays.
- The player opens no window on the screen and takes no keys.

## Edge cases

- A name that is taken already. Nothing is written over, and the command says so.
- PIX, CMake or the C++ compiler is missing. The command names what is missing and stops.
- The export lacks a line the player needs, since a new PIX writes it differently. Nothing is built, and the command names the line.
- `SHADER` names no compute shader of the frame. The frame fails with that name.
- `FILE` is missing or the card refuses the shader. The frame fails and says why.
- The player ends without finishing, as on a lost graphics card. The frame fails and says so, and no old result is read in its place.
- A texture the copy cannot read, one with several samples a texel. It is left out and counted in the table's last line.
- Two textures of one name. Each is compared with its own, told apart by its place in the frame.
- A picture that is there in one run and not in another. That is a difference and fails the frame.

## Out of scope

- The run in the live game and the check for flashing, parts two and three of TODO-013.
- What the mod does on the processor, the texture pool, the ground's heights and the DirectStorage switch. The frame holds what the game had written by then.
- DLSS and the final picture after it, which the export cannot play.

## Decisions

- **Is this the best method?** PIX's own program is the one way found that plays a capture of this game with a shader changed. The programming interface PIX got in 2026 reads captures and their timings, and its reference in `docs/pixapi.zip` has no call that changes a shader in a replay, read on 2026-12-22 for 2612.15. `pixtool` has none either.
- RenderDoc can replace a shader through its scripts and was not tried, since the captures in hand are PIX's and nobody has shown it with this game's DirectStorage and reserved textures. GFXReconstruct is out for the same reason.
- The live game is out for this part. Wind, clouds and traffic move on their own, so no two runs match to the texel.
- The first replays of 2026-12-22 were patched by hand with the object numbers of one capture. The export carries the game's own names for its textures and shaders, 13,619 of them in free roam, so the player finds everything by name and one player fits every capture.
- The player is C++ since the program it goes into is. It is a development tool's file, never part of the mod.
- The limits come from the first runs of 2026-12-22 with the game's own shader swapped for itself. About 60 of 72 pictures were the same in every texel each time, the depth among them. The rest are glass, smoke, mirrors and what is made from them, where the number of texels that differ jumped from 289 to 1,468 between two such pairs of runs while few of them showed. So the noise is counted by what shows, and one texel in ten thousand comes on top. With two runs of the game the game's own shader once failed against itself, since the two lay close together by luck, so there are three.
- An error measure made for the eye, NVIDIA's FLIP among them, is not needed, since the frames stand still and nearly every picture repeats exactly.
- The nothing hidden run empties the game's far depth picture before the frame, `depthResolveTarget`, so its own test finds nothing in front of anything. No third shader is needed for it.
- **The weakest point:** a frame shows one moment, so flicker over time is not seen, and what the set does not hold is not tested. Frames captured at speed are the answer to the first in part, since the capture carries the last frame's depth, which is what the culling is late by.

## Proof

- The two frames in hand, free roam and the Nürburgring. The culling shader of BUILD-016 passes on both, with the depth picture unchanged.
- The game's own shader swapped for itself changes nothing beyond the noise.
- A shader broken on purpose fails, and the table shows where.
- `brain gates` green.

## Changes

- 2026-12-22, from the first runs. The game's own shader swapped for itself passed three times of three in free roam and once on the Nürburgring. A shader with its safety margins taken out lost 127 texels and failed, and one that drops every object 60 to 61 m away lost 213 and failed on the depth and on the colours.
- 2026-12-22. The culling shader of BUILD-016 does not pass, so the first line under Proof was wrong to promise it. It loses 7 texels in free roam and 23 on the Nürburgring where the game's own loses none, as BUILD-016 says under its Changes. The rule stays strict. Loosening it until our shader passes would blind the bench to the next one.
- 2026-12-22, from the owner's nine captures. Three of them play with holes in the ground, two in the forest and one at night, though the game had drawn it. PIX seems to leave out the levels of the height textures that are only partly in memory, which is a guess from how one of them is written in the export. The bench took grass under that ground for lost and blamed our shader. So a capture now carries its own witness. The depth of the frame before is the game's own, and a replay whose lower half is empty in more than one texel in a hundred where that frame had something within 50 m is thrown out before anything is compared. The first try counted the whole picture and threw out three good captures, where trees had shifted against the sky.
- 2026-12-22, from the cockpit. The bench said our culling shader costs 3 ms more there than the game's, and a real drive has no such cost. PIX holds the game for a fifth of a second as it captures, so the camera had gone 9.7 m since the frame before, and 5 to 16 m in the other captures at speed. The timing also plays the frame over and over, so the depth it tests against is the frame's own while the numbers still speak of a camera 9.7 m behind. Now the player puts the last camera where this frame's is and lets this one go on by its real step, half a metre at most. The pictures keep the whole step, since a harder test is welcome there.
- 2026-12-22. Captures at speed hold DirectStorage's copies too. PIX marks its upload buffer in a way Direct3D refuses outside PIX, so the mark is taken out, and a copy list takes no time stamp.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The tests of the export's changes, the comparison and the verdict | | agent | done |
| 2 | The player | | agent | done |
| 3 | The changes to the export and the build | | agent | done |
| 4 | The comparison, the table and the verdict | | agent | done |
| 5 | The two frames in hand and a shader broken on purpose | | agent | done |
| 6 | The docs | | agent | done |
| 7 | The gates green | | agent | done |
| 8 | About ten more captures from the owner | | agent | done |

