---
name: BUILD-038-the-world-keeps-moving-while-the-physics-stalls
kind: build-spec
description: where the physics stands still for a moment, the player's car and the camera go on by their own speed to the frame's moment, so the world no longer halts for one picture and leaps in the next
updated: 2026-12-25
links: [bugs/BUG-028-cars-and-houses-flash-in-other-places-more-often-after-a-graphics-change-and-at-low-frame-rates.md, build-specs/BUILD-035-cars-and-the-world-stand-where-they-are-at-the-frame-s-own-moment.md, docs/systems/physics-and-the-frame.md]
author: ecstra
editor: ecstra
status: closed
branch: fix/things-that-jump-out-of-place
born: 2026-12-25
done: 2026-12-25
---

## Goal

Two to three times a minute the physics stands still for some 15 ms, often twice within two seconds. The game then draws the world where it was, and the next picture leaps by twice the usual way. The owner sees the world snap and cars beside the road jump back and forth. After this those pictures show the world where it should be.

## Behaviour

- The mod already moves a frame's copy of each car to the frame's own moment, by a step of 3 ms at most. That limit goes up to 45 ms ahead. Back it stays at one step.
- The camera follows, since it goes by that copy, and so does everything seen from it.
- The summary at exit says how often a car was carried over a stall and by how much at most.

## Edge cases

- **A pause.** The physics stands still for good. The car must not run ahead and come back as the drive goes on. The mod takes the pause from the game's own mark for it, which is still to be found. Where it is not found, the car goes back to the physics' place over 20 frames once the physics is behind by more than 45 ms.
- A crash, a jump to the pits or a reset. A car whose place or speed changes at once in the step after a stall is off by what the crash did, for one picture. Today it is off by the whole stall.
- A slow or stopped car. It is moved by its speed, so by next to nothing.
- A stall of over 45 ms, as while a world loads. The car stands after 45 ms and the rest is a leap, a smaller one than today.
- A race. The other cars are taken from the physics the same way and are carried too. Traffic goes by the frame's time and never stalled.
- NVIDIA, AMD and Intel, any memory, any resolution. The stall is the processor's. A slower one has it longer, up to the limit.
- A game build whose bytes differ. It stands down as BUILD-035 does.

## Out of scope

- The long frames of the game's own thread at the same places, which BUILD-037 looks into.
- Why the physics stalls. Its thread would have to be sampled in the same way.

## Decisions

- **Is this the best method?** The cause is measured, a car that is 6 to 18 ms too old in a few frames of each of three drives, after which the world leaps. The owner's clip shows the same halt and leap, and in it the car's age was not recorded. Taking the stall out of the physics would be the root, and nobody knows yet what holds it. It would also have to hold on every processor, where carrying the car over does so by itself. A delay of the picture, so that there is always a step on either side, was weighed. It costs 15 ms of lag in every frame for a fault of a few a minute.
- 45 ms is two and a half times the longest stall that was measured, 17.8 ms. At 45 ms the car is 0.9 cm off in the middle and 2.4 in 99 of 100.
- **The weakest point** is the pause. It is the one time the physics stops and the car should too.

## Proof

- Tests of the rule, over a steady drive, a stall of 15 ms, one of 60, a pause and its end, and a step that is over already.
- The fix's own code over the recorded drives. The world goes on by the frame's own time to within 3 ms in each of the frames that `logs/tools/stale1.py` finds there, 2.2 to 2.8 a minute.
- `brain gates` green.
- One launch by the owner with the development build, on the usual road by the Ringwerk, with clips where he still sees a snap. `logs/tools/stale1.py` finds the stalls and the camera's way in the same frames shows no halt.

## Changes

- 2026-12-25, 14:15, the owner's ack, "Build it". At 14:18 he adds "we might need to see and fix that issue at the root cause if possible?" So BUILD-037 looks at the physics' thread too, in the same launch.
- The pause is found. The game asks `0x1582CD0`, which looks at two bytes of the controller, and the mod reads the same two. So no car goes back over 20 frames, and one that stands in a pause is a step on at most, as before.
- After a pause a frame can still take the cars of the step the physics stood at. They stay a step on until the next step comes. In a replay nothing need say pause, and there the physics is behind by minutes. So beyond 200 ms it counts as standing too.
- A test of BUILD-035 said that a car is a step on at most where the physics is 20 ms behind. The owner gave his word to change that one number at 14:16. The test of the summary keeps its lines, and its third frame is a paused one now.
- **The fix's own code over the three recorded drives.** In 52 frames of cars that drive the physics was behind by over 3.5 ms. The fix puts each car within 2.6 mm of where the physics had it at that moment, 0.3 to 0.6 mm in the middle, where the game has it 38 to 69 cm off in the middle and 91 at most. The world goes on by the frame's own time in every one.
- **The owner's drive, 2026-12-25, 14:44 to 14:55**, `logs/carried-1-20261225`. The physics had stalled in 28 frames and the cars were carried over all of them. In the 8 at speed the fix's own code puts the car within 1.4 mm, where the game has it 56 cm off in the middle and 95 at most. He paused three times. His one clip shows a stutter, BUG-034, and no snap.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | done |
| 2 | The game's mark for a pause | | agent | done |
| 3 | The rule, tests first | | agent | done |
| 4 | The docs and the gates green | | agent | done |
| 5 | The owner's drive | | agent | done |

