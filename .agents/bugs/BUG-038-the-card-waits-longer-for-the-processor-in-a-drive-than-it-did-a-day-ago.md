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

**What may take the processor's time.** None of it is shown yet.

- The check has the game record more. All threads together take 7.05 ms a frame with it and 5.76 without, `acevo_recording.csv` in memory-1. Players get this one.
- The counting of every draw, in test builds since 9b80807 of 25 December 22:05.
- The two samplers run from outside, `spin.py` and `threadcpu.py`. Both ran in small-1, `spin.py` in no drive before it, and it halts each thread it looks at.

## Next

- A drive with the player build and only PresentMon and the card's clock, so it is known what a player gets.
- A test build whose key turns the recorders, so one drive shows what they cost.
- The speed run before the pictures from now on.
- Then make the check cheaper to record.
