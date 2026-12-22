---
name: BUG-011-a-car-reset-in-free-roam-can-leave-the-loading-screen-up-for-good
kind: bug
description: after a reset of the car the loading screen kept drawing for minutes while the loading threads span on a full texture pool, and the hang fix did not step in since the picture never froze
updated: 2026-12-22
links: [bugs/BUG-001-the-game-hangs-after-free-roam-with-its-resource-manager-spinning.md, docs/ops/the-bench.md]
author: ecstra
editor: ecstra
status: fixed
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

- 2026-12-22, 20:33, the old version without PIX. A change of DLSS at the menu had cut the texture pool to 630 MB, and free roam then stayed on its loading screen for more than eight minutes with the pool at 10,080 of 10,080 tiles and loads waiting on it all the while. The game answered Windows and drew the screen, so the hang fix did not act. TODO-014 has the launch, and a full snapshot of the game's memory in that state is kept beside its logs.

## Cause

Not proven. It looks like the wait of BUG-001 behind a loading screen that still draws. PIX makes it likelier, since it slows the loads and takes memory of its own.

## Fix

BUILD-020. The ground no longer runs the pool over, and a load that waits on a full pool for long gives up although the screen still draws. In the drive of 2026-12-22 at 22:41 a car reset and a second visit to free roam both came through, and the pool never filled.
