---
name: BUG-016-the-game-ends-with-ran-out-of-jobs-when-a-replay-is-jumped-about-in-too-fast
kind: bug
description: each jump in a free roam replay queues thousands of loads, and jumps quicker than they are done fill the game's fixed list of jobs, which ends the game, with and without the mod's fixes
updated: 2026-12-23
links: [bugs/BUG-015-the-graphics-card-faults-while-the-game-drops-a-lot-at-once-and-the-game-ends.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: loading
reported: 2026-12-23
---

## Problem

On 2026-12-23 the owner jumped about in a free roam replay as fast as he could, and the game ended.

## Evidence

- 0.10.2, a development build of 5ae4b13 with every fix left out, session `crash-a-no-fixes-20261223`. The game's log says `Exception thrown: Ran out of jobs` at 10:18:16, thrown at `0x2A95D17` on the game's own thread.
- The loads left open went from 5,272 to 24,573 in the three seconds before it. A jump makes a few thousand, and they were not done when the next one came.
- No graphics card fault was logged, so this is not BUG-015.

## Cause

The game's own. Its list of jobs has a fixed length, and it ends the game where the list is full. In play nothing was seen to come near it, the most being 5,395 while the menu loaded.

## Fix

None planned. Free roam replays are the test build's doing, and the testbench waits for the loads before it jumps again.
