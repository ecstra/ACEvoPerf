---
name: BUG-008-textures-sharpen-late-and-shift-sideways-in-free-roam
kind: bug
description: shading and textures become clear only when near, and shift a little to the left or right as they do, with and without the mod's changes
updated: 2026-12-22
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

## Cause

Not known. Which tiles the pool keeps, and why it stays full while parked, is the place to look. The sideways shift would fit a level of the texture that is laid out half a texel off from the next.

## Fix

None yet. It goes with winning back the wasted video memory.
