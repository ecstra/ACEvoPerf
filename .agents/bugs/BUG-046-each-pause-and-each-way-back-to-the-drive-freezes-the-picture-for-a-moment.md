---
name: BUG-046-each-pause-and-each-way-back-to-the-drive-freezes-the-picture-for-a-moment
kind: bug
description: pausing or resuming in free roam makes one frame of 150 to 180 ms and two to four of 60 to 95, since the game's own thread waits until the menu's engine has built the whole page anew
updated: 2026-12-26
links: [docs/systems/ui-engine.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: ui
reported: 2026-12-26
---

## Problem

Pausing and going on stutters each time. The owner on 2026-12-26 at 18:22, "it stutters evertime i pause and reusme now".

## Evidence

- `logs/tools/pauses.py` over five sessions. A way back to the drive has one frame of 151 to 180 ms and two to four of 60 to 95 behind it, some 300 to 430 ms lost in all. A pause costs 130 to 445 ms.
- **It is not new.** `jobs-1-20261226` at 15:38:00 has 157, 81 and 63 ms, `looks-1-20261226` at 10:14:48 has 176 and `carried-1-20261225` at 14:47:34 has 156, all before BUILD-050. `garage-3-20261226` with it has 153 to 169.
- In all of them the game's own thread stands in the call at `0x8FD7F9`, 143 to 146 ms of the long frame, in the drawing step `0x8FD650`.
- The game loads a whole page for each of the two ways, `ingame.html` for the pause and `hud.html` for the drive, as its log says each time.
- In `carried-1-20261225` 47 to 62 frames over 22 ms came with each of the last four, a second or more in all. Why is not known, and it is most like BUG-040.

## Cause

Not read yet to its end. The menu's engine runs as a job on a helper, and the drawing seems to wait for it at `0x8FD7F9`. While it builds a page that takes 40 to 145 ms.

Whether the game does the same without the mod is not known, but nothing of the mod's stands in that way.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Read what `0x8FD7F9` waits for, and whether a frame could go on with the menu's last picture while a page is being built | | agent | pending |

