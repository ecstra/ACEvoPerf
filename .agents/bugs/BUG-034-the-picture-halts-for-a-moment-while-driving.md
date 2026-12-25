---
name: BUG-034-the-picture-halts-for-a-moment-while-driving
kind: bug
description: while driving in free roam a frame takes 25 to 67 ms where 15 is usual, some 20 times a minute, since the game's own thread gives back card memory, waits for the driver or waits for its other threads
updated: 2026-12-25
links: [bugs/BUG-028-cars-and-houses-flash-in-other-places-more-often-after-a-graphics-change-and-at-low-frame-rates.md, build-specs/BUILD-037-test-builds-write-down-what-the-game-does-in-a-long-frame.md, build-specs/BUILD-039-the-game-cleans-up-without-holding-a-frame-or-the-physics.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: performance
reported: 2026-12-25
---

## Problem

While driving in free roam the picture stands still for a few pictures and goes on. The owner on 2026-12-25 at 14:55, of a clip he took in doubt, "it might have been a stutter than world shifting. Check logs." He was right. It is also what his clips 1 and 4 of 13:57 show, BUG-028.

## Evidence

All from his drive of 14:44 to 14:55 with the development build of 4941545, `logs/carried-1-20261225`, free roam by the Ringwerk, from 14:52 on at 200 percent. The recorder is BUILD-037's. RVAs are of the 0.10.2 exe.

- **The clip.** Its picture stands still for four pictures, 67 ms, at 259.18 s, 4.3 s before its end. The game's frame of 14:49:03.480 took 67 ms where 16 is usual, and the thread spent 53 of them in one call of the driver.
- 97 long frames in the 5 minutes at his own settings, pauses left out, and 41 in the 3 minutes at 200 percent. One is over 8 ms longer than its neighbours. Many lie at the places the earlier drives had them, 2769, 6158 and 3016, 5262 and 3552, 4840 among them, `logs/tools/snaps2.py`.
- What the thread did for at least 4 ms of them, `logs/tools/stall_tiles.py`, `stall_waits.py` and `stall_kinds.py`.

| What | Frames of 97 | Longest | At 200 percent, of 41 |
|---|---|---|---|
| Waits for jobs of the game's other threads | 31 | 49 ms | 15 |
| Gives back textures and buffers to the card | 21 | 46 ms | 13 |
| Maps texture tiles and waits for a lock in the driver | 13 | 67 ms | 2 |
| None of these for long | 38 | 51 ms | 17 |

- For one second from 14:50:45.3 the card itself took 60 ms a frame where 15 is usual, all of its passes 3 to 7 times longer. Its power went from 104 to 87 W. The card stood at 87 degrees and was held back by heat in 52 of 100 readings of the drive, and in all at 200 percent. Those frames are not in the table. Whether it was the heat is not known.

## Cause

- **Card memory given back.** The start of a frame, `0x1F1C0D0`, empties a list of things the card is done with, `0x1EA3B90`, and gives every one of them back at once, `0x206D000`. For each the driver frees its addresses through Windows, and all of that is on the game's own thread. The frames come 1.03 s apart, as the passes of the texture streamer do, so they are most likely the textures it drops. Taken away since BUILD-039, which the next drive has to show.
- **Tiles mapped.** `0x2083970` hands the new tiles to the driver, `UpdateTileMappings`, on the game's thread. The driver stands in `RtlEnterCriticalSection`, so another thread holds its lock. Which one is not known. Threads that make or drop textures are the likely ones.
- **Jobs.** `0x2A96200` waits for a group of jobs and runs other jobs meanwhile. The waits are in the update of the world, `0x9D7780` and `0x1FBCD40`. Which jobs come late is not known.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Spread the giving back of card memory over the frames | | agent | pending |
| 2 | Name the thread that holds the driver's lock, and take the wait away | | agent | pending |
| 3 | Name the jobs that come late | | agent | pending |

