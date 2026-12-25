---
name: BUILD-035-cars-and-the-world-stand-where-they-are-at-the-frame-s-own-moment
kind: build-spec
description: the camera and all cars are shown between two physics steps instead of on one, at the frame's own moment, so the world stops shaking by up to 3 ms of movement
updated: 2026-12-25
links: [bugs/BUG-028-cars-and-houses-flash-in-other-places-more-often-after-a-graphics-change-and-at-low-frame-rates.md, build-specs/BUILD-034-test-builds-write-down-where-things-are-drawn-to-find-what-jumps.md]
author: ecstra
editor: ecstra
status: draft
branch: fix/things-that-jump-out-of-place
born: 2026-12-25
---

## Goal

While driving, the road and the whole world shake a little against the car, and cars in front shake against the road. The physics runs in steps of 3 ms and the game shows whole steps, so a frame of 13 ms shows 12 or 15 ms of movement. After this every frame shows its own moment.

## Behaviour

- The camera and every car that comes from the physics stand where they are at the moment the frame asks for them, between two steps. A drive at one speed moves the world by the same way for the same time, with no whole steps left in it.
- A car moves as one piece. Its body, its wheels and whatever else hangs on it are moved alike.
- The time handed out with the places is the moment they are shown for.
- Nothing waits. The physics stands 0 to 3 ms ahead of the clock, so the moment asked for has already been worked out. What is shown is on time, where today it is up to 3 ms early, 1.5 on average.
- The physics itself, the steering, lap times and what is sent online stay as they are.
- The log has a line at the end of a session with the frames it moved, by how much on average and at most, and how often the physics was behind.

## Edge cases

- The physics is behind the clock, as in a stutter or a pause. The last step is shown as it is, as today.
- A car is set to another place, as at a restart or a jump on the map. It is moved back by its new speed and never shown between the two places.
- A speed that is no number, or one no car reaches. That car is left as it is.
- Slow motion. The time between is counted in the physics' own time.
- Replays and menus get their places another way and are not touched.
- Online, other players' cars come through the same list and are moved alike.
- **The card, its memory and the resolution** change nothing, since all of it is worked out by the processor before anything is drawn. The frame rate does. The lower it is, the smaller a step is against a frame, and the way a car moves in 3 ms is the same at any.
- Linux through Proton reads the same clock.
- A game build whose bytes differ. The fix stands down with one line.

## Out of scope

- Cars that jump at 50 m, the next step of BUG-028.
- Houses, trees and shadows that change in steps, BUG-031 and BUG-032.
- What a graphics change adds, until this is out of the way.

## Decisions

- **Is this the best method?** The cause is read from the exe and measured. The camera's way is a whole number of 3 ms steps to within 0.006 of one over 17,364 frames, and there is one place where the picture gets all cars, `0x12B0150`. There each car's body is moved back by its own speed and turning for the time left until its step's end. The game's physics is built on a kind of solver that moves a body by the speed it has at the end of a step, so moving it back by that speed gives the very line between the two steps.
- The game's own switch for it was weighed. It does nothing, since its result is written over, and it was made for the camera alone.
- Keeping the last two steps and blending them was weighed. It gives the same places, needs a second hook on the physics' thread and a copy of every car each 3 ms, and shows a car between two places when it is set to another one. It is what is left if the speeds in the list turn out not to fit.
- Shorter physics steps were weighed. They change how cars drive and cost the processor.
- Frames held to a multiple of 3 ms were weighed. That costs frame rate, and screens do not show in such steps.
- Showing the cars at the time the traffic goes by was weighed. It makes both fit, and shows the player's own car later than today.
- **The traffic goes by another clock**, read earlier in the frame, and that is about half of what shakes a car in front. What the game waits for between the two is not known. The first launch measures it, and what to do about it goes under Changes before it is built.
- **The weakest point** is a number in a car's data that moves with the car and is not known to do so. It would stay up to 3 ms behind the body, 12 cm at 150 km/h. So the first launch writes the data of a few cars down as it is, step after step. Each number that moves with a car is found from that and is either moved too or named here with the reason it is not.

## Proof

- From the first launch, that a car's speed times 3 ms is the way between two steps, for the body and for the turning, in curves, over kerbs and in a crash. If it is not, blending two steps takes its place.
- Tests over made up cars, at one speed, in a curve, set to another place, with the physics behind, in slow motion and with a speed that is no number.
- Tests that a car's parts keep their places to each other.
- `brain gates` green.
- Two launches by the owner. The first is a short drive with a test build that only writes down. The second is one road twice, without the fix and with it, held against each other by the way the world moves for the time each frame took. Today that is off by 1.6 and 1.9 ms (rms), and about half of it, counted by its square, is the steps.
- A player's machine alone can show other processors and frame rates, by the line in the log.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec, acked by the owner | | agent | pending |
| 2 | A test build that writes down the clocks of each frame and the data of a few cars step by step, tests first | | agent | pending |
| 3 | The owner's short drive with it | | agent | pending |
| 4 | What moves with a car, what the traffic's clock needs, and the change to this spec | | agent | pending |
| 5 | The fix, tests first | | agent | pending |
| 6 | The docs and the gates green | | agent | pending |
| 7 | The owner's two drives, without the fix and with it | | agent | pending |
