---
name: BUG-039-the-owner-s-pc-went-down-as-the-game-started
kind: bug
description: on 2026-12-26 at 14:53 the whole machine went down some 3 s after the game's process started, before any code of the mod had run, and Windows kept no crash code
updated: 2026-12-26
links: [build-specs/BUILD-047-the-game-s-own-thread-no-longer-caps-a-drive.md]
author: ecstra
editor: ecstra
status: open
severity: breaks
area: stability
reported: 2026-12-26
---

## Problem

The owner on 2026-12-26 at 14:56. "bad news. the entire PC crashed. I booted it again". It was the second launch for BUILD-047, with the test build 2d98995 in the game folder and three recorders running beside it.

## Evidence

All of it lies in `logs/pc-down-1-20261226`.

- The game's log starts at 14:53:23.18 and ends at 14:53:25.01, 1.8 s in. The last look at the card is from 14:53:26.0, at 48 degrees, 19 W and hardly any load. Windows started again at 14:55:15.
- **The mod had not run.** It wakes with the game's first call to DirectStorage, which came 7.8 s after the start at the earliest in 87 launches. Its log of that launch does not exist, and it has no `DllMain`.
- Windows' event 41 has the code 0 and no dump was written, so it was no blue screen. No hardware error and no fault of the graphics driver was logged in the minutes before.
- Event 41 stands 14 more times in the system's log since June, two on 2026-12-06 and nine between 2026-10-10 and 2026-10-17. One of them has a code, 292, on 2026-10-16.
- The game had crashed at 14:45:49, by the cut into 8 pieces of the draft before, and the machine ran on for seven and a half minutes after that.
- The graphics driver had reset itself at 11:11:10, during a test of the agent's own in the lab, and the game ran well in several launches after it.
- Running beside it were `gpulog.sh` with `nvidia-smi` once a second and PresentMon, as in all launches before, and `machine.py`, new that day, which asks Windows for its counters and for each program's processor time.

## Cause

Not known. The mod's code is ruled out for this launch. What is left is the machine itself, a driver, the game's start with something in the way, or the recorders beside it.

## Next

- The owner at 15:01, "the picture froze. I had to force shut down. I guess it might be windows. lets try now?". So the machine hung and he ended it by the power button, which fits event 41 with no code.
- 15:02 to 15:04, the player build with no recorder beside it started and drove as always. 15:04 to 15:13, the test build 2d98995 with `gpulog.sh` and PresentMon, a drive of eight minutes, no freeze either.
- `machine.py` stays out of the next launches. If the machine ever hangs without it, it is cleared.
