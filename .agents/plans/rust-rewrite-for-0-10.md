---
name: rust-rewrite-for-0-10
kind: plan
description: rewrite ACEvoPerf in Rust against 0.10, aiming at fixes, smoothness, quality of life, frame rate and 6 GB cards
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
status: open
by: owner
born: 2026-12-13
---

## Why

The owner set it in these words.

- "This is going to be a proper rust re-write"
- "a rust rewrite + 0.10 (not one after the other) and it goes to the same repo"
- "with this version of the mod, we are directly aiming at fixes, smoothness, QoL and performance (FPS, 1%) directly. + making it work on 6GB cards even more properly as compared to last time."

0.10 already carries every fix of the C++ mod, so the rewrite starts close to blank and goes after what 0.10 still gets wrong, free roam above all.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | the foundation, Agent Setup as a project, the rules, slim docs and an empty workspace | BUILD-001 | owner | pending |
| 2 | The proxy passing everything through on 0.10.1, with the diagnostics crate and a log of the game's DLSS calls | | owner | pending |
| 3 | Measure free roam on plain 0.10.1, frame times, 1 percent lows, loading phases and video memory | | owner | pending |
| 4 | Video memory on 6 GB cards, pools sized from what is free at each load or settings change and never growing back, and the free roam load hang after it | | owner | pending |
| 5 | Shorter loads, free roam first | | owner | pending |
| 6 | Free roam smoothness, frame rate and 1 percent lows | | owner | pending |
| 7 | DLSS smearing around the car and its antennas in chase cam | | owner | pending |
| 8 | DLSS frame generation on RTX 20 and 30 cards as a separate opt in add-on, once the owner gives the go | | owner | pending |
| 9 | The release, readme, changelog and zip, then this history appended to the ACEvoPerf repository with the C++ files dropped | | owner | pending |

## Done when

The Rust ACEvoPerf is out for 0.10, every shipped fix proven by the owner's launch on 0.10, and this repository's history lives on in the ACEvoPerf repository.
