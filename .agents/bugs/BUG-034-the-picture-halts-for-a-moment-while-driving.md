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

**The drive with BUILD-039, 2026-12-25, 15:33 to 15:38**, `logs/cleaned-1-20261225`, development build 9c2b813, the same roads at the same settings, with DLSS to Quality and back at 15:35:56.

- 32 long frames in 4.1 minutes of driving, 8 a minute, where the drive before had 18. The ones that came a second apart are gone. The physics stood still once, right after the pause, where it had 15 times in 8 minutes.
- 50,922 old textures and buffers were given back in 6,358 frames. No frame while driving spent long on the giving back itself. In 3 frames it waited over 4 ms for the lock below.
- **Who holds the driver's lock is found.** In every one of the frames that wait for it a `Resource Manager Worker` holds it, `logs/tools/stall_who.py`. That is a loading thread of the game's own, in the same function, `0x2083970`, called at `0x21AEA70` as a texture is loaded. The driver keeps its lock through one call, and in every look at a block of up to 46 ms the same thread was inside one, 90 of 101 looks within 1.3 KB of the driver's code.
- What made that call slow was not known then. On the owner's card, outside of the game, 340 scattered tiles take 1 ms and 1,024 take 2 to 4. None of these made it slower, each kind of queue, a pool with 13,000 tiles in use, 6,000 textures alive, 1,000 textures on the same tiles, or 200 textures on end, where a second thread got the lock within half a millisecond. The next drive named it.
- 13,521 of 14,955 looks at the workers in late frames found one with nothing to do. So few jobs come late, and the waits for jobs went from 31 frames to 8.
- **The place where fps fell to 43 to 51**, 15:35:30 to 15:35:33, was the recorder's doing and is in no player build. It had taken 17 GB of memory by then, `docs/ops/measuring.md`, and Windows took 9 GB of the game's own out of the machine's 32 GB in those three seconds.
- **Fps near the Ringwerk** is the same as in the day's other drives where nothing disturbed it. Within 450 m of 3920, 4840 it was 61.6 on the way out and 64.8 on the way back, against 62.4, 64.5 and 63.1 before, `logs/tools/near.py`. The start of the drive, those three seconds and the graphics change all fell in there, which made 60.2 of it. Over all shared places it was 64.1 against 64.8 in the drive before and 67 in the morning, with 4 of 100 more work for the card. NVIDIA's recording runs since the afternoon, and the one step of the card's that grew with it is the overlay's, so it is the likely reason. Sessions of 74 to 79 fps on 2026-12-24 were replays, which draw no mirrors and no HUD.

**The drive with the first draft of BUILD-040, 2026-12-25, 16:18 to 16:22**, `logs/parts-1-20261225`, development build 5c8a9e2, with NVIDIA's recording off.

- **What holds the driver up is the ground.** Of 20,171 textures placed, the slow ones are the levels of the ground's heights, 14, 25 and 81 tiles, 7 to 123 ms a call. A tile that held another kind of texture before takes the driver long, `docs/systems/texture-streamer.md`. The draft did not cut those calls, so they were as before.
- 20 long frames in 3.5 minutes, 6 a minute, the longest 36 ms and none over 40. 14 of them had such a call under way.
- **NVIDIA's recording costs some 2.5 fps.** At the same places it was 66.8 without it against 64.2 and 64.6 in the two drives with it, and 66.9 in the morning, with 6 of 100 less work for the card.
- Memory stood at 13.9 GB, as before the recorder's fault.
- The game ended as the owner paused, by the development build's look at the game's threads, TODO-026. It is in no player build.

**The drive with BUILD-040 as it is, 2026-12-25, 16:46 to 16:49**, `logs/ground-parts-1-20261225`, development build b0b3a92, `logs/tools/sums.py`.

| Drive | Fps | 1 percent low | Over 25 ms a minute | Over 40 ms a minute | Longest |
|---|---|---|---|---|---|
| 14:47, before BUILD-039 | 66 | 40 | 14.6 | 1.0 | 67 ms |
| 16:19, first draft of BUILD-040 | 67 | 46 | 3.7 | 0 | 36 ms |
| 16:46, BUILD-040 | 66 | 45 | 2.2 | 0.4 | 43 ms |

- Memory 13.8 GB, the card's 4.0 of 4.8 GB, 69 to 87 degrees and held back by heat in 6 of 100 readings.
- The one frame over 40 ms came as ten squares of ground were placed one behind the other, BUILD-040 has what would halve it.

## Cause

- **Card memory given back.** The start of a frame, `0x1F1C0D0`, empties a list of things the card is done with, `0x1EA3B90`, and gives every one of them back at once, `0x206D000`. For each the driver frees its addresses through Windows, and all of that is on the game's own thread. The frames come 1.03 s apart, as the passes of the texture streamer do, so they are most likely the textures it drops. Gone since BUILD-039.
- **Tiles mapped.** `0x2083970` hands the new tiles to the driver, `UpdateTileMappings`, on the game's thread. The driver stands in `RtlEnterCriticalSection`, so another thread holds its lock. It is a loading thread of the game's that maps a whole texture in one call. The slow ones are the ground's heights, whose tiles change from one kind of texture to another. BUILD-040 has them mapped a tile at a time where that is slow.
- **Jobs.** `0x2A96200` waits for a group of jobs and runs other jobs meanwhile. The waits are in the update of the world, `0x9D7780` and `0x1FBCD40`. Which jobs come late is not known.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Spread the giving back of card memory over the frames | | agent | done |
| 2 | Name the thread that holds the driver's lock, and take the wait away | | agent | done |
| 3 | Name the jobs that come late | | agent | done |
| 4 | Have the loading thread rest after each slow part, so a frame with many calls into the driver waits half as long, with the stable 80 | | agent | pending |

