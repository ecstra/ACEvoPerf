---
name: BUILD-006-tile-pool-diagnostics-and-a-size-experiment
kind: build-spec
description: a development build logs how full the texture tile pool runs while driving, and an experiment build makes it 1280 MB, to show whether a bigger pool clears the blur
updated: 2026-12-13
links: [bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md]
author: ecstra
editor: ecstra
status: draft
branch: feat/memory-sizing
born: 2026-12-13
---

## Goal

Show how full the texture tile pool runs while driving, and whether a bigger pool clears the blur in free roam (BUG-002), so the sizing fix is built on numbers.

## Behaviour

- In a development build, at setup and on exe stamp `0x6B1BDFE2` only, the mod checks the 18 bytes at RVA `0x1F58E68`, the game handing its renderer and the mesh streamer's budget block to the pool sizing at RVA `0x1ED5E50` (`lea r8,[r15+13B8h]`, `lea rdx,[r15+1190h]`, `mov rcx,[r15+8]`, `call`). Where they match, it points that call at a stub of its own that stores the renderer (`rcx`) and the budget block (`r8`) and jumps on into the game's call unchanged. On a mismatch it logs one line and patches nothing.
- From then on the memory sampler writes `acevo_pools.csv` four times a second, with the performance counter, the local time, the tile pool's tiles in use, its size and its peak, read from the streaming object at the renderer's `+0x10`, the mesh budget from the block's `+0x98`, and the passes texture loads made through the tile wait since the last row.
- Every 10 s the log gets one line with the tile pool's use, its size and the most tiles in use in those 10 s.
- An experiment build also sets the game's own `tile_pool_mb` setting (RVA `0x7203520`) to 1280 before the game makes the pool, so the game makes it at 1280 MB and skips its own sizing for the session. It checks the setting still reads 0 before writing, and the game's log shows `[Tile Pool] sized to 1280 MB`.

## Edge cases

- The game makes the pool after the mod's setup, at 20:38:46.653 against the setup at 20:38:46.165 in the last launch. Where the setting is read before the mod writes it, the game's log shows 1024 MB and the experiment says so.
- Every read of the game's objects goes through the process's memory functions, and a read that fails leaves the row's values empty.
- Neither the stub nor the setting reaches a player build.

## Out of scope

- The sizing fix itself, specced from what these launches show.
- Finding the mesh streamer's use, which no field found so far holds.

## Decisions

- DEC-003, every probe lives in `acevo-diag` behind the `diag` feature. The stub, the typed reads of the pools and the write of the setting live in `acevo-hook`, with the offsets in `acevo-sys`. The 1280 MB experiment is its own feature of the entry crate.
- No new crate.

## Proof

- `brain gates` green, with unit tests for the stub's bytes, the pool's fields read from memory laid out as the game's, and the CSV rows.
- Two launches, a measurement each, on the same free roam route with PresentMon. The first at the game's own sizes shows the pool's use while driving. The second at 1280 MB shows whether the blur clears, and what it costs in video memory against the budget and in frame times. The owner judges the blur by eye, with screenshots of the same spots.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Tests for the stub, the pool reads and the rows, failing first | | agent | pending |
| 2 | The offsets in acevo-sys and the stub and reads in acevo-hook | | agent | pending |
| 3 | The pools file and the summary line in acevo-diag, and the experiment feature | | agent | pending |
| 4 | The gates green | | agent | pending |
| 5 | The owner's launch at the game's own sizes | | agent | pending |
| 6 | The owner's launch at 1280 MB | | agent | pending |

