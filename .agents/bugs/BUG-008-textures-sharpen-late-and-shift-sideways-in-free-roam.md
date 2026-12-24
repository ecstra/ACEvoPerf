---
name: BUG-008-textures-sharpen-late-and-shift-sideways-in-free-roam
kind: bug
description: shading and textures become clear only when near, and shift a little to the left or right as they do, with and without the mod's changes
updated: 2026-12-24
links: [docs/systems/texture-streamer.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: streaming
reported: 2026-12-22
---

## Problem

Driving in free roam, shading and textures sharpen only when near. As one does, it shifts a little to the left or right into its place. After three to four minutes textures turn blurry for a while.

## Evidence

- 2026-12-22, 0.10.2, seen by the owner in both runs of the day, sessions `four-fixes-1-20261222` and `old-version-1-20261222`, so it is the game's own.
- The texture pool ran full in both, at 13:39:49 with 1,262 MB, 1.7 million passes of loads waiting for a tile in ten seconds, and at 13:56:33 with 1,024 MB, 7.1 million passes. Those are the moments of the blur.
- The pool sits at 95 percent from the first minute on, parked too.
- 2026-12-22, 21:17, the owner after a drive with all the fixes. "A gradual radius based popin. Like grass in the distant is clearerer only near the car and it redraws or something. Shadows and lighting in the distant is the biggest popin that I can see but that existed in base game as well."
- For the grass the game's files say why, read from the 0.10.1 package. It is drawn in full within 3 m, as flat cards from 35 m on, and thinned out with the distance. The mod's culling shader keeps the same instances at the same detail levels with the same fading as the game's own, held against each other on 300 random worlds, so it changes none of that. Smoother steps are work for the better looks that come as an option.
- 2026-12-24, 14:23, the owner, after the ground in parts gave other textures 121 MB more: "dont forget about moving textures, blurry cars, buildings and posters". The moving textures are taken for the sideways shift of this bug. The blurry ones are in BUG-002.
- 2026-12-24, 20:32, the owner in session `pool-fit-2-20261224`, where the card stood still for 180 ms every 5 s: "every stutter shifted the textures side to side before settling and made it very wierd to drive". So a long frame sets it off too, with no texture getting sharper. That speaks for the steps that mix frames over time, DLSS among them, and is a lead to look at.

## Cause

Not known. Which tiles the pool keeps, and why it stays full while parked, is the place to look. The sideways shift would fit a level of the texture that is laid out half a texel off from the next.

## Fix

None yet. It goes with winning back the wasted video memory.
