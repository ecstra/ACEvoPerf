---
name: BUG-035-the-graphics-driver-stands-still-for-a-second-and-a-half-once-in-a-while
kind: bug
description: twice so far nine frames in a row took 94 to 268 ms with the card idle and every call into its driver taking some 75 ms, with and without the mod's fades, and what does it is not known
updated: 2026-12-25
links: [bugs/BUG-034-the-picture-halts-for-a-moment-while-driving.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: performance
reported: 2026-12-25
---

## Problem

The owner on 2026-12-25 at 18:25, after a replay pass. "The game was stuttering and slowing/fasting in a loop (slow, then fast catchup, then slow again, etc... not FPS, the game itself)". Most of that was the pass itself, whose second run goes faster for half a second in every two, `docs/ops/measuring.md`. The first run had one real halt.

## Evidence

- `logs/houses-1-20261225`, 18:19:25.4. Nine frames in a row took 264, 175, 172, 172, 174, 173, 167, 94 and 160 ms. Before and after it was 12 to 15.
- `logs/verify-3-old-20261222`, 20:41:31, the launch of an old version of the mod, without most of what it does now. Nine frames in a row took 268, 178, 180, 168, 181, 176, 173, 96 and 163 ms.
- The two are the same within a few milliseconds, so one thing does both.
- In the one of the 25th the card was idle, 34 W and 1 of 100 load, and its own steps took as long as always, 14 ms a frame. Placing 1 to 4 tiles of a texture took 73 to 79 ms where a tenth is usual. So the driver held every call up.
- `nvidia-smi`, which `gpulog.sh` asks once a second, took a second longer to answer.
- Not a pipeline that is built for the first time. That takes 6 to 17 ms outside of the game and holds nothing up, `logs/tools/build.cpp`. And up to 42 new ones came up in earlier launches without such a halt.
- Not GHelper, whose log has nothing at the moment. Windows' own logs have nothing within 10 s of it.
- No other launch with frame times has four frames over 90 ms in a row but while its world loads.

## Cause

Not known. `nvidia-smi` runs in every measured launch and has not been ruled out. It never runs for a player.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Look for the same nine frames in every launch from now on, `logs/tools/halts.py` | | agent | pending |
| 2 | A launch without `nvidia-smi` beside it where it comes back | | agent | pending |

