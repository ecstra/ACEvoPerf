---
name: BUG-011-a-car-reset-in-free-roam-can-leave-the-loading-screen-up-for-good
kind: bug
description: after a reset of the car the loading screen kept drawing for minutes while the loading threads span on a full texture pool, and the hang fix did not step in since the picture never froze
updated: 2026-12-22
links: [bugs/BUG-001-the-game-hangs-after-free-roam-with-its-resource-manager-spinning.md, docs/ops/the-bench.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: stability
reported: 2026-12-22
---

## Problem

The owner flipped the car in free roam on 2026-12-22, pressed the car reset, and the game stayed on its loading screen until he ended it.

## Evidence

- 0.10.2 under PIX with the player build of 50def09, session `stuck-reset-1-20261222`. The game's log ends at 16:58:35 with the pause menu, and nothing followed for more than three minutes.
- The window answered Windows, the graphics card was 90 percent busy and the video memory full at 5,465 of 6,144 MB. The game had 19.5 GB committed, and the machine had 2 GB left to commit.
- Four threads ran flat out. The stacks show all three resource manager workers busy, switching from one task to the next, as in BUG-001.
- The mod's hang fix wrote nothing. It cancels a load only once the frames stop for 10 s and the window reads as hung, and here the loading screen kept drawing.
- `acevo-tools hang` found no worker in the slot loop in 20 tries. Its places may still be those of 0.10.1, which is to be checked.

- 2026-12-22, 20:06, a drive without PIX. The texture pool was full with loads waiting for 49 s while the game went on drawing, and only the freeze on leaving free roam let the mod's fix end it. So the state happens in normal play, and BUG-002 has the numbers.

## Cause

Not proven. It looks like the wait of BUG-001 behind a loading screen that still draws. PIX makes it likelier, since it slows the loads and takes memory of its own.

## Fix

None yet. The hang fix needs a rule for a load that waits on the full pool while a loading screen is up.
