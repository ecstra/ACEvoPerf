---
name: TODO-013-a-bench-that-plays-the-same-run-with-and-without-the-mod
kind: todo
description: one recorded run played with the old and the new build, so speed and picture are compared at the same places and a flash or a wrong material is caught before a player sees it
updated: 2026-12-24
links: [docs/research/free-roam-frame-capture-2026-12-22.md, build-specs/BUILD-024-two-passes-of-the-same-replay-compared-for-speed-memory-and-picture.md]
author: ecstra
editor: ecstra
status: open
by: owner
area: tooling
born: 2026-12-22
---

## What

The owner asked for it on 2026-12-22 in these words.

- "We also need a way to measure the game with and without the mod (same route, same everything pixel to pixel) as a bench so that we dont have the same issues as 0.3.1 had (flashing, this that)"
- "If we have a perfect run recorded, you can use that as the new test bench (graphics and testing everything and recompiling with new stuff and seeing the graphical changes if any) somehow."

Three parts are proposed.

1. A library of about ten captured frames, among them ones at speed, in the cockpit, at night, in rain, beside the track's fences and in a full grid. One command plays each with the old and the new shaders and lists the pixels and the milliseconds that differ.
2. A run in the live game. On a track the game's own replay, in free roam a camera path the development build records once and plays back. The development build switches the fixes on and off every few seconds, so both sides share the place, the heat and the hour.
3. A check for flashing, the same paused moment watched for a second or two, with and without the fixes.

## Why

Two drives by hand never match, so a comparison today says little about the picture and is rough about speed.

- Captured frames played back through PIX's export are the same to the pixel every time, and the culling shader in them can be swapped. Two frames are in hand, both parked. They show no motion, no DLSS and nothing the processor's side of the mod does.
- The game saves and loads replays, with a jump to a time and a slower or faster play. Its replay controllers are for the instant race, the hot stint and the time attack. None was found for free roam.
- Wind, clouds and traffic move on their own, so two live runs differ even without the mod. A comparison needs the difference between two runs of the same build as its allowance.
- GFXReconstruct records everything a D3D12 game sends to the graphics card, for as long as the game runs. Its own guide says on DirectStorage that "GFXR could not fully support the feature", https://github.com/LunarG/gfxreconstruct/blob/dev/USAGE_desktop_D3D12.md, and this game is built on it. It gives no figure for the size of a recording. It would also play back fixed commands, so nothing the processor's side of the mod does would run.

The owner asked again on 2026-12-23, "I meant that you would record a video playback instead of just one frame", and whether a whole drive would then be the same to the pixel for each change. What was found that day.

- One captured frame is 1.1 to 1.5 GB, since each holds what is in video memory. Eight minutes at 30 frames a second would be about 19 TB, so single captures are no way to keep a drive.
- The game's own replays keep where the cars were and not the picture. The files in its `Replay` folder are 0.6 to 46 MB. None there is from free roam.
- A camera path of 60 places a second for eight minutes would be about 2 MB.
- A drive played back in the live game is never the same to the pixel. The same build is played twice first, and only what differs by more than those two do counts. The captured frames stay for the check to the pixel.
- The exe has a free camera, `CameraFree`. Whether the mod can lead it along a path in free roam, and whether the world loads around it, is not checked yet.

## Where it stands

On 2026-12-24, counted against the three parts.

- Part 1 is in since BUILD-019, `docs/ops/the-bench.md`, with two frames, both parked. The other frames are still to be captured.
- Part 2 is built with BUILD-024 and waits for its first passes in the game. A replay is played for each version instead of switching the fixes within one drive, since most of them change what the world loads and keeps for minutes.
- Part 3, the check for flashing, is not built. A pass keeps a picture every two seconds, which meets a flash only by chance. It needs a few frames in a row at one moment, which the testbench can now have, since it sets the replay's pace and takes the picture of any frame.

## Done when

One command or one launch says for a new build which places got slower and which pictures changed, and a flashing fence planted on purpose is caught.
