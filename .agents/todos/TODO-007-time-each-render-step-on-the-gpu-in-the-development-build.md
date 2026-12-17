---
name: TODO-007-time-each-render-step-on-the-gpu-in-the-development-build
kind: todo
description: a development launch measures the GPU time of each of the game's render steps, so the leads of DEC-007 are ranked on ACE's own numbers
updated: 2026-12-17
links: [decisions/DEC-007-acevoperf-replaces-the-game-s-slow-parts-with-its-own-sodium-style.md]
author: ecstra
editor: ecstra
status: done
by: owner
area: render
born: 2026-12-17
done: 2026-12-17
---

## What

The owner's go on 2026-12-17, "yes, start with the timing tool", after the plain summary that every lead in the 2026-12-16 research is ranked on other games' numbers and that one development launch timing each of ACE's render steps would rank them on its own.

## Why

DEC-007 makes the mod replace the game's slow rendering parts with its own, and the research in `docs/research/replacing-render-steps.md` names candidates, sun shadows, the forests, clouds and fog, without knowing what any of them costs on ACE. The exe names a command list per pass, such as `ZPrepass static`, `csmWrite` and `volumetrics`, so timing each command list on the GPU may name each step's cost with no PIX.

## Done when

A development launch's session folder holds the GPU time of each of the game's command lists in free roam and on a track, lined up with PresentMon's frames, and `acevo-tools` prints each step's milliseconds per frame for each part of the run.
