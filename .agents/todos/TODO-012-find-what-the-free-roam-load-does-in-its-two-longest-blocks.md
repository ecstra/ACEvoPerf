---
name: TODO-012-find-what-the-free-roam-load-does-in-its-two-longest-blocks
kind: todo
description: the physics scene and the world setup hold the game's thread for about 10 of the 28.8 s of a free roam load, and nobody has looked inside
updated: 2026-12-22
links: [docs/research/speed-beyond-the-render-frame.md, docs/research/loading-and-stutter-leads.md, plans/rust-rewrite-for-0-10.md]
author: ecstra
editor: ecstra
status: open
by: agent
area: loading
born: 2026-12-22
---

## What

Sample the game thread's stack through a free roam load and name the functions the physics scene block, 5.1 s, and the world setup block, 4.7 s, spend their time in.

## Why

Shorter loads are step 5 of the plan `rust-rewrite-for-0-10`. GTA Online's load fell from 6 minutes to under 2 once a sampler showed two slow functions.

## Done when

A research doc names the functions that hold most of both blocks and says for each whether the mod can cache it, split it over threads or not touch it.
