---
name: free-roam-baseline-2026-12-13
kind: doc
description: frame times and memory of the first measured free roam run on 0.10.1, GPU bound at 17 ms with video memory under budget
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
---

# Free roam baseline, 2026-12-13

The first run with the memory sampler and PresentMon side by side, on 0.10.1 with the pass through development DLL, which changes nothing in the game.

## The run

- The reference machine at 1080p, DLSS Ultra Quality, motion blur off, FXAA on, Reflex On+Boost, warm shader caches, and no settings change in the session.
- View distances were Custom at Ultra values, trees 6000 m, objects 5000 m, vegetation 1000 m and overall 16000 m, with Ultra grass, clouds and volumetrics, carried over from the owner's 0.9.1 settings. The Eifel trees are authored to 5000 m with far shadows, so free roam drew forest out to 5 km, a share of its GPU time no run has split out yet.
- A Nürburgring GP practice, then free roam, then a pause and a quit to the desktop, which hung (BUG-001).
- PresentMon 2.5.1 ran without elevation. It listed the game as `<unknown>`, so its rows are picked by process id, and its `CPUStartQPC` lined up with the sampler's counter at 9,999,992 counts a second.

## Numbers

| Stretch | Average | 1% low | Median frame | GPU busy median | Video memory | Committed |
|---|---|---|---|---|---|---|
| Nürburgring GP, first 40 s | 95 fps | 42 fps | 10.3 ms | 10.2 ms | 4.1 to 4.2 of 4.9 GB | 10.1 to 10.3 GB |
| Nürburgring GP, after a pause | 96 fps | 73 fps | 10.4 ms | 10.4 ms | 4.2 of 5.0 GB | 10.2 to 10.4 GB |
| Free roam, 3 min 17 s | 55 fps | 32 fps | 17.0 ms | 17.0 ms | 4.2 to 4.3 of 4.9 to 5.0 GB | 13.8 to 14.4 GB |

## What it says

- Free roam is bound by the GPU. Its busy time matches the frame time at 17 ms against 10.4 ms on the Nürburgring, so the frame rate gap is GPU work, not loading or the CPU.
- Its 1% low comes from a broad band of slow frames near 31 ms. Only 6 frames passed 33 ms and one passed 100 ms in the whole stretch.
- Video memory stayed about 700 MB under the budget, so this run had no memory pressure on the card.
- Free roam holds about 4 GB more committed memory than the Nürburgring, 14.4 GB, which the reference machine's 32 GB and 38.7 GB commit limit hold with room to spare.
- The free roam load took 30.75 s.

The files are in `logs/memory-diag-20261213/` on the reference machine.
