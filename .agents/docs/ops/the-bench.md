---
name: the-bench
kind: doc
description: how captured frames are taken, added and played with one of our shaders in place of the game's, and how the table is read
updated: 2026-12-22
links: [build-specs/BUILD-019-a-bench-that-plays-captured-frames-with-and-without-our-shaders.md, docs/ops/building-the-culling-shader.md, docs/research/free-roam-frame-capture-2026-12-22.md]
author: ecstra
editor: ecstra
---

# The bench

The bench plays captured frames of the game with the game's own shaders and with one of ours, and lists every picture that changed and the GPU time of both. It needs no launch of the game once a frame is captured. The frames and everything made from them hold the game's content, so they stay under `logs/bench/`, which git ignores, and never leave the machine.

## What it needs

- PIX, whose newest version under Program Files is used.
- Visual Studio with its C++ tools and CMake. A CMake of its own on the PATH is not used, since PIX asks for 3.30 or newer.
- About 2 GB of disk a frame.

## Take a capture

The owner starts the game through PIX, since the game makes its device before the mod is there. `logs/captures/capture.cmd` on the reference machine holds the command line. F11 takes a frame. A capture for the bench is taken **without the mod's changes to the drawing**, `culling` and `ground`, so the frame holds the game's own work. A frame at speed is worth more than a parked one, since it carries the depth of the frame before, which is what our culling is late by.

## Add it and play it

```powershell
cargo run --release -p acevo-tools -- bench add logs\captures\rain.wpix rain-at-speed
cargo run --release -p acevo-tools -- bench run --swap InstanceVisibilityInstanceCullWithHiZOcclusionCulling=crates\acevo-culling\src\culling.dxil
```

Adding a frame takes about a minute, and playing one takes 45 to 75 s. `bench run` plays every frame, or the ones named after it. The name before the `=` is the game's own for the shader, as its log and PIX show it. The game stays closed meanwhile, since both want the whole graphics card.

## Read the table

- **changed:** the texels that differ from the game's picture at all.
- **shown:** the ones where a channel moved by more than a tenth of the texel's brightest one, so an eye could see it.
- **noise shown:** the same between runs of the game's own shaders. Glass, smoke and mirrors never come out the same twice. The game plays three times, and the widest gap between two of them counts.
- **lost from the depth picture:** the texels where something is missing that is there when nothing is hidden. On a frame at speed the game's own shader loses some too.
- **failed:** a picture the game draws the same each time changed in one texel, one with noise showed more than twice the noise and one texel in ten thousand, or our shader lost more than the game's.

`logs/bench/<name>/results/` keeps the pictures of the last run, each a plain block of texels, with `pictures.csv` beside them. The ending of a file is Direct3D's number for its format.

## Trust it

- The game's own shader swapped for itself has to pass. `acevo-tools exe bytes` reads it out of the exe at the place in `acevo-sys`.
- A shader broken on purpose has to fail. Change a margin in a copy of the source and compile that.
- The rain frame draws its see-through layer, `oitReveal` and what is made from it, another way now and then, in 3 of 20 plays with the game's own shader and in 2 of 20 with ours. So a frame that fails on see-through pictures alone is played again before it is believed.

## The time it gives

PIX holds the game for about a fifth of a second as it captures. So in a capture taken while driving the camera went 5 to 16 m since the frame before, where 108 km/h at 60 fps makes half a metre. For the pictures that is a harder test than any road, which is welcome. For the time it is wrong, since a culling that looks at the last frame has the hardest work there. So while timing, the player shortens the camera's step to half a metre along its way, and a frame where the camera stood keeps its standing. The turn of a corner is left out.

## Captures it throws out

Some captures of free roam play with holes in the ground. The bench holds the lower half of the replay, where the ground is, against the depth the game itself left behind a frame before. It says so and stops where more than one texel in a hundred is empty that had something within 50 m. The upper half does not count, since trees shift against the sky as the camera moves. Such a capture says nothing about a shader. Another one of the same place, taken after a few seconds of standing still, may play whole, which is not tried yet.

A result that looks bad is checked by eye before it is believed. `pixtool open-capture <file> save-screenshot <png>` gives the picture the player saw.

## What it cannot see

- DLSS and what comes after it, since the exported program cannot play them.
- Flicker over time, since a frame is one moment.
- What the mod does on the processor, the texture pool, the ground's heights and loading.

## How it works

PIX writes a capture as a C++ program, with every object under the name the game gave it. The bench puts a player of its own into that program, three files under `crates/acevo-tools/src/bench/`, and changes ten kinds of line so that it runs. A new PIX may write those lines differently. `bench add` then names the one it misses and builds nothing. The program carries the game's file name, `AssettoCorsaEVO.exe`, so the driver treats it as it treats the game, and it is not the game. It opens no window.
