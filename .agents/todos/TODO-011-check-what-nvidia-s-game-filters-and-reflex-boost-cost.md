---
name: TODO-011-check-what-nvidia-s-game-filters-and-reflex-boost-cost
kind: todo
description: the filter DLL runs in nearly every logged session and the owner plays on Reflex On with Boost, and either may slow the game or heat the laptop
updated: 2026-12-22
links: [docs/research/speed-beyond-the-render-frame.md]
author: ecstra
editor: ecstra
status: open
by: agent
area: tooling
born: 2026-12-22
---

## What

Three short runs over the same drive, as it is now, with NVIDIA's game filters off, and with Reflex On in place of On with Boost, reading frame time, GPU clock, power and temperature.

## Why

If either costs time, every baseline so far carries it. Neither can ship as a fix, since both are the player's own settings, but the readme can tell players and our measurements can leave them out.

## Done when

The three runs are compared in a research doc, and `docs/ops/measuring.md` says which of the two has to be off for a measured run.
