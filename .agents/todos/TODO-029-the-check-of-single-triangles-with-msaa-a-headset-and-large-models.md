---
name: TODO-029-the-check-of-single-triangles-with-msaa-a-headset-and-large-models
kind: todo
description: the check that leaves hidden triangles out of the main drawing step rests for players with MSAA or a headset, and for models with more than 65,535 corners, so they win nothing from it
updated: 2026-12-26
links: [build-specs/BUILD-043-only-triangles-that-can-show-go-through-the-main-drawing-step.md]
author: ecstra
editor: ecstra
status: open
by: agent
area: render
born: 2026-12-26
---

## What

The check of BUILD-043 gives every draw back to the game in two cases, since it could lose something there. With MSAA a triangle may cover one sample of a pixel whose middle it misses, and the depth the check reads is made of several samples in a way that is not read yet. With a headset both eyes are drawn at once by two views, and the check knows the left one alone. Models with 32 bit indices are left to the game as well, since the check's list of corners has 16 bits each.

Since the owner's list of 2026-12-26 at 19:41 every fix has to work with all settings and in VR, so this one, the largest gain in fps of all, falls short of the project's rules until both are built.

- MSAA: read how the game makes one depth out of the samples. Then let a triangle count for every pixel it touches, and take the farthest sample.
- A headset: `renderPassData` has `viewRight` at 1,696 and `projectionRight` at 1,760. Look at each triangle in both views and keep it where either shows it. Nobody here has a headset, so a player has to try it.
- 32 bit indices: count first how many of the main pass's triangles they are.

## Done when

- A player with MSAA on sees the same picture and more frames, with the lab's pictures as the proof.
- The two others are built or closed with the numbers that say they win nothing.
