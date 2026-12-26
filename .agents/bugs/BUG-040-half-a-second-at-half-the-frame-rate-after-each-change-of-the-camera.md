---
name: BUG-040-half-a-second-at-half-the-frame-rate-after-each-change-of-the-camera
kind: bug
description: each time the camera changes in free roam, on foot, back in the car or in a pause, the card draws the clouds whole for 32 frames, 11 to 12 ms more in each, so 72 fps fall to some 40 for half a second
updated: 2026-12-26
links: [build-specs/BUILD-048-the-world-is-ready-sooner.md]
author: ecstra
editor: ecstra
status: open
severity: nit
area: performance
reported: 2026-12-26
---

## Problem

Found on 2026-12-26 in the owner's drive of 15:37 to 15:43, not reported by him. Right after he got out of the car, got back in and paused, the frame rate falls to some 40 for half a second to two and a half.

## Evidence

- `logs/tools/fogspikes.py` over four sessions. The step `volumetrics`, fog and clouds, takes 11 to 12 ms where 0.9 is usual, in bursts of 32 frames nearly each time, some of 64 or more where one change follows another.
- `logs/jobs-1-20261226`, 65 of the 69 long frames that wait for the card are of this kind. In plain driving there is none, and `logs/threads-1-20261226` has none in eight minutes but while it loads.
- `logs/mirrors-2-20261226`, 17:22:33, the owner changes to the driver's seat, and 33 frames of 27 to 30 ms follow, a whole second at half the frame rate. They are 33 of the 42 frames over 22 ms of that drive.
- The clouds spread their work over 16 frames, so 32 are two rounds. Most likely the game draws all of it in each frame until the picture has settled, which is not read in its code yet.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Read where the 32 comes from, and whether one whole frame and then the usual sixteenth look the same | | agent | pending |

