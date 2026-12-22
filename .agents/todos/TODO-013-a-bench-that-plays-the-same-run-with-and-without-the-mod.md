---
name: TODO-013-a-bench-that-plays-the-same-run-with-and-without-the-mod
kind: todo
description: one recorded run played with the old and the new build, so speed and picture are compared at the same places and a flash or a wrong material is caught before a player sees it
updated: 2026-12-22
links: [docs/research/free-roam-frame-capture-2026-12-22.md]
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
- GFXReconstruct records everything a D3D12 game sends to the graphics card. Nothing found says whether it takes DirectStorage and reserved textures, which this game is built on.

## Done when

One command or one launch says for a new build which places got slower and which pictures changed, and a flashing fence planted on purpose is caught.
