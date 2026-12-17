---
name: TODO-008-the-steps-command-gives-each-chunk-to-its-step-and-merges-the-two-copies
kind: todo
description: acevo-tools steps counts each drawcallChunk list toward the named list before it and merges each step's #0 and #1 copies, as the first launch's reading needed a script for
updated: 2026-12-17
links: [build-specs/BUILD-010-time-each-render-step-on-the-gpu-in-the-development-build.md, docs/research/free-roam-gpu-steps-2026-12-17.md]
author: ecstra
editor: ecstra
status: done
by: agent
area: tooling
born: 2026-12-17
done: 2026-12-17
---

## What

The first launch of the GPU timer on 2026-12-17 showed the game records its heaviest steps as `drawcallChunk #<copy>.<n>` lists that follow the step they belong to, and names every step twice, `#0` and `#1`, alternating between frames. `acevo-tools steps` lists each chunk and each copy apart, so the reading in `docs/research/free-roam-gpu-steps-2026-12-17.md` needed a script to give each chunk to its step and merge the copies.

## Why

Every later launch, the free roam splits and the A and B runs of each replacement, reads its steps off this command, and a chunk counted apart hides which step it belongs to.

## Done when

`acevo-tools steps` counts each `drawcallChunk` row toward the last named list before it in the same submission order, merges a step's `#0` and `#1` copies into one, and gives the first launch's session the numbers the write-up gives.
