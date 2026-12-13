---
name: BUG-001-the-game-hangs-after-free-roam-with-its-resource-manager-spinning
kind: bug
description: after free roam the game thread and three resource manager workers spin in the same exe code and the window stops responding, on plain 0.10.1 too
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
status: open
severity: breaks
area: stability
reported: 2026-12-13
---

## Problem

After free roam the game can hang. The window stops responding, the frame counter keeps running in the first case, and only ending the process gets out. Plain 0.10.1 does it with no mod, so it is the game's own, and two of five free roam sessions on 2026-12-13 ended this way.

## Evidence

- 17:43, plain 0.10.1 with no mod: a free roam load logged its last profiler lines (`Track resources streaming took 15.59 s`, `Finished loading content\tracks\eifel\eifel.scene`, `thread boost OFF`), then the game hung until the owner force closed it. That session had shrunk its pools to a 512 MB texture pool and a 448 MB mesh budget after a settings change.
- 18:50, with the pass through development DLL: after about four minutes of free roam the owner paused and chose to quit to the desktop. The game's log stops in the pause menu's setup, and the window stopped responding.
- Thread stacks of the hung 18:50 process, read with `cdb` attached without stopping it: the `GameThread` and `Resource Manager Worker` 0, 1 and 2 were the four running threads, all inside the same stretch of the exe. The game thread sat at RVA `0x2A76643`, called from `0x2A78AE8` and `0x787100`, and the three workers at `0x2A76F7A`, `0x2A7683D`, `0x2A786EB` and `0x2A72CB8`. Every other thread was waiting, the mod's own sampler and DirectStorage's threads among them.
- In the 18:50 session video memory stood at 4.3 GB of a 4.9 to 5 GB budget and the process had 14.3 GB committed, so neither was exhausted.
- The stacks, a minidump of the hung process and both sessions' logs are in `logs/memory-diag-20261213/` and `logs/freeroam-stuck-20261213/` on the reference machine, which git ignores.
