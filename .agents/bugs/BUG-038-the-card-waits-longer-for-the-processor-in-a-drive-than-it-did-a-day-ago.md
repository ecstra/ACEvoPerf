---
name: BUG-038-the-card-waits-longer-for-the-processor-in-a-drive-than-it-did-a-day-ago
kind: bug
description: a drive on 2026-12-26 ran 1 ms a frame slower than two of the day before at the same places, the card did 1 ms less work and stood idle 1 ms more, and what the processor does more is not known
updated: 2026-12-26
links: [plans/free-roam-at-80-fps.md, todos/TODO-031-what-the-processor-does-while-it-waits-and-the-heat-it-makes-for-the-card.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: performance
reported: 2026-12-26
---

## Problem

The owner on 2026-12-26 at 13:30. "Usually near ringwerks without traffic in reolay, it usuallky reaches 90-100 fps before, this time it was lower (even in normal play, while driving, it reaches hihh 50s near city, which it never did before today). (today, not this specific branch)". He is right on both. The mod takes work off the card and the frame does not get shorter by it, since the card waits for the processor instead, and in the replay heat takes the rest.

## Evidence

**The drive.** Seconds driven the same way through the same 64 m squares, against the drives `steps-2-20261225` and `parts-1-20261225`, which match each other within 0.04 ms over 66 places. `logs/tools/cellturns.py` and `cellcmp.py`.

| Session | Build | Against the two, ms a frame |
|---|---|---|
| cleaned-1, 25 December 15:33 | 9c2b813 | 0.55 slower, give or take 0.08 |
| ground-parts-1, 25 December 16:46 | b0b3a92 | 0.34 slower, give or take 0.07 |
| triangles-1, 26 December 08:46, check on | 6608062 | 0.14 slower, give or take 0.11 |
| looks-1, 26 December 10:13, check on | 8e3f913 | 0.42 slower, give or take 0.26 |
| small-1, 26 December 13:07, check on | 44d4658 | 1.05 slower, give or take 0.21 |

The clock was the same or higher. The check of hidden triangles wins 1 to 1.7 ms of the card in turns, so with it on each of the last three should have been faster.

`logs/tools/startwait.py` and `waitby.py` say where it went. The recorded steps of the card fell from 13.5 to 12.6 ms a frame, and its wait for the first list of a frame rose from 1.06 to 2.18 ms, 2 to 3 ms in the towns. The last 90 s of small-1 are no drive and weigh in that 2.18. So the processor holds the frame there and not the card. PresentMon says the card was busy all the time in small-1, which its own steps disprove, so that number is not to be used alone.

**The replay.** `logs/tools/whole.py`, 307 s, no traffic.

| Session | fps | Card at work, ms | MHz | Million cycles | Waits, ms |
|---|---|---|---|---|---|
| loads-1, 25 December | 72.3 | 13.28 | 1,708 | 22.7 | 0.49 |
| pairs-1, check off | 67.6 | 14.07 | 1,616 | 22.7 | 0.61 |
| pairs-1, check on | 71.3 | 13.16 | 1,616 | 21.3 | 0.77 |
| small-1, all on | 71.6 | 12.93 | 1,605 | 20.7 | 0.92 |

The card has 8.5 percent less to do and ran 6 percent slower from heat, since the speed run came after 11 minutes of pictures, where the older ones came first on a cooler laptop. At the Ringwerk, second 120 to 135, it was 90 fps on the 25th, 83 with the check off and 80 with it on, since the card is quick there and waits for the processor.

**The game's own thread is what holds a drive back**, read on 2026-12-26 at 14:00. The frame's start is recorded with the end of the thread's wait for the card, `acevo_clocks.csv`, so the rest of the frame is what the thread needs, `logs/tools/thread.py`. In the drives of the 25th that is 13.8 to 13.9 ms, in the long replay 10.9 with the check off. The card gets all of a frame's work in one go, 14.1 ms behind its top. So a drive has always been capped at some 70 fps, and whatever is added to that thread costs frames at once. TODO-033 and TODO-034 are about the cap.

**When it began.** The thread's time against the drives of 10:50 and 11:23 on the 25th, same places, same way.

| Drive | The thread, ms a frame | Known reason |
|---|---|---|
| 25 December 12:44 | 0.4 more | None |
| 15:33 | 0.5 more | NVIDIA's recording was on |
| 16:18 | 0.1 more | |
| 16:46 | 0.6 more | None. The ground in parts, BUILD-040, went in between, and its slow parts add 0.02 |
| 26 December 08:46 | 0.6 more | 0.1 is the check of BUILD-043 |
| 10:13 | 0.8 more | 0.46 is the check in two looks, BUILD-044 |
| 13:07 | 1.5 more | 0.46 the check, some 0.2 the coarser ground and the two samplers |

- **The check of hidden triangles costs the thread 0.46 ms** in the drive of 10:13, give or take 0.06, 0.57 in the replay of 10:37 and 0.41 in that of 11:53, by turns, `logs/tools/threadturns.py`. All threads together record 10.2 ms a frame with it and 7.5 without, `recper.py`. Where the card is the limit it still wins, 1.7 ms of the frame in the forest.
- The coarser ground and the samplers together cost 0.23 in the replay, give or take 0.07, against the one of 10:37.
- The processor was no slower. Passes with nothing to draw took as long to record in all sessions.
- **Not explained** is about half a millisecond in every drive since 16:46, and what is left of the 1.5. The first drive of the table shows that two drives can lie 0.4 apart with nothing changed.

**Beside the game** a hidden window of Raycast's draws some 80 pictures a second in every session since 17 December, `logs/tools/others.py`, and takes a fifth of a core. It is no reason for the drop, but it heats the laptop.

## Next

- TODO-033, more threads that draw, and TODO-034, the physics asleep while it waits, in one test build with a key for each.
- The check made cheaper to record.
- The speed run before the pictures from now on, and no samplers in a run whose speed counts.
