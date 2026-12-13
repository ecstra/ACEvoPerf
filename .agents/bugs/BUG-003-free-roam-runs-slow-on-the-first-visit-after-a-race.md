---
name: BUG-003-free-roam-runs-slow-on-the-first-visit-after-a-race
kind: bug
description: free roam right after a race ran 30 to 40 fps, and the next visit through the menu ran 60 to 70, with memory and pools the same in both
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
status: open
severity: bug
area: performance
reported: 2026-12-13
---

## Problem

After a normal race, the owner went back to the menu and into free roam, and the frame rate sat at 30 to 40 fps. Quitting free roam to the menu and starting it again gave 60 to 70 fps. Seen once, on 2026-12-13 at 20:15 on the reference machine, with the safety test build of the tile wait fix and Ultra view distances.

## Evidence

- The two free roam visits held the same memory. Video memory averaged 4434 and 4458 MB of a 5002 and 5043 MB budget, shared memory 864 and 867 MB, committed memory 14.5 and 14.8 GB.
- Neither load resized the memory pools. The game sized them once at startup, a 1158 MB mesh budget and texture pool, and logged no change at either free roam load.
- The game's log shows the same lines in both visits, with no pipeline compiles after the startup preload.
- Not yet measured: frame times and GPU busy time in each visit, which say whether the slow visit had more GPU work, more CPU work or something else.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The owner repeats a race, then free roam twice through the menu, with PresentMon recording, to see the slow first visit again | | agent | pending |
| 2 | A cause from the frame times and GPU busy time of each visit | | agent | pending |
| 3 | A fix spec for the owner's ack, from what the cause turns out to be | | agent | pending |

