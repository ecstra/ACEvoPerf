---
name: BUG-010-the-game-does-not-answer-windows-for-half-a-minute-at-every-start
kind: bug
description: the window stays white for 25 to 33 s at launch while the game prepares 575 pipelines on the thread that answers Windows, so a click brings up the not responding box, with and without the mod's changes
updated: 2026-12-22
links: [docs/research/loading-and-stutter-leads.md, docs/systems/shaders-and-pipelines.md, plans/rust-rewrite-for-0-10.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: loading
reported: 2026-12-22
---

## Problem

The owner's words on 2026-12-22, "the game takes too long at the start, nearly crashes if i click on anything". A click on the white window brings up Windows' box that the game is not responding.

## Evidence

- Session `crash-test-1-20261222`, 0.10.2, the log says `PSO Cache: preloading 575 pipelines` at 14:04:21.493 and `preload completed` at 14:04:54.363, 32.9 s later.
- After the graphics change in the same session the same 575 took 0.2 s, most likely since the driver still had them.
- It does it with and without the mod's changes. On 0.10.1 five launches took 14.7 to 29.6 s for 557 pipelines.

## Cause

The game's own. It has the driver build every pipeline of its list on the thread that also answers Windows, so the window is dead until the last one is done.

## Fix

None yet. It belongs with load times, step 5 of the order in the plan. Building the pipelines on worker threads while the menu shows is the first lead of the startup part of `docs/research/loading-and-stutter-leads.md`.
