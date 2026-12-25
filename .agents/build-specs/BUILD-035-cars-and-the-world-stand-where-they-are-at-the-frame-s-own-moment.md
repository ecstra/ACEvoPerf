---
name: BUILD-035-cars-and-the-world-stand-where-they-are-at-the-frame-s-own-moment
kind: build-spec
description: the camera and all cars are shown between two physics steps instead of on one, at the frame's own moment, so the world stops shaking by up to 3 ms of movement
updated: 2026-12-25
links: [bugs/BUG-028-cars-and-houses-flash-in-other-places-more-often-after-a-graphics-change-and-at-low-frame-rates.md, build-specs/BUILD-034-test-builds-write-down-where-things-are-drawn-to-find-what-jumps.md]
author: ecstra
editor: ecstra
status: closed
branch: fix/things-that-jump-out-of-place
born: 2026-12-25
done: 2026-12-25
---

## Goal

While driving, the road and the whole world shake a little against the car, and cars in front shake against the road. The physics runs in steps of 3 ms and the game shows whole steps, so a frame of 13 ms shows 12 or 15 ms of movement. After this every frame shows its own moment.

## Behaviour

- The camera and every car that comes from the physics stand where they are at the moment the frame asks for them, between two steps. A drive at one speed moves the world by the same way for the same time, with no whole steps left in it.
- A car moves as one piece. Its body, its wheels and whatever else hangs on it are moved alike.
- The traffic and all else that moves by the time a frame took goes by the same moments, so a car in front keeps its place on the road.
- Nothing waits. The physics stands up to 3 ms ahead of the clock or up to 1 ms behind it, and what is shown is on time.
- The physics itself, the steering, lap times and what is sent online stay as they are.
- The log has a line at the end of a session with the frames it moved, by how much on average and at most, and how often the physics was behind.

## Edge cases

- The physics is behind the clock, as in a stutter or a pause. The car is shown one step ahead of the last one at most, and stands there until the physics goes on.
- A frame that takes over 0.2 s, or the first one of all. The game counts it as 0.2 s, and its time is left as the game has it.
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

## Changes

From the first launch, 2026-12-25, 10:50 to 10:56, `logs/steps-1-20261225/`, 24,376 frames and 110,677 steps, with a change to Quality and back at 10:53. Read with `logs/tools/steps1.py` to `steps6.py`.

- **Moving a car by its own speed is right.** Over 99,477 steps while driving, its speed times 3 ms is the way between two steps to 0.19 mm in the middle and 0.45 mm in 99 of 100, which is as fine as the game's numbers are there. Its turning fits as exactly. So nothing of the last step has to be kept.
- **What moves with a car.** Its body's matrix at `+0x14`, four matrices of wheels at `+0x54` and four at `+0x154`, its place once more at `+0x2D4` and where its four tyres touch the ground at `+0x5D0`. All follow the body to within half a millimetre a step. Its speed is at `+0x2C8` and its turning, in the world, at `+0x2F8`. Not moved are the four directions of the ground under the tyres at `+0x600`, which belong to the ground. No other number of a car is a place in the world near it.
- **A step can be over already.** It takes some 0.8 ms to work one out, so in 21 to 27 of 100 frames the step at hand ended up to 1 ms before the frame asks. So a car is moved ahead as well as back, by one step at most either way. In a stutter or a pause it stands one step ahead of the last one, which keeps it from jumping as the physics stops and goes on.
- **The traffic's clock is read before a wait.** At the top of a frame the game reads its clock and works out how long the last frame took, which moves the traffic and all else that is animated. Then the start of the frame, `0x1F1C0D0`, sleeps for Reflex and waits for the card, 0.4 ms in the middle, over 3 ms in 8 to 13 of 100 frames and up to 8 ms. Only then are the cars taken. So the two are 1.9 ms apart (rms), and by over 3 ms in 6 to 8 of 100 frames.
- **So the fix reads the clock again after the wait**, at `0x79E032`, and hands on the time between two such readings as the time the frame took. The car is shown for that same moment, so both go by one clock. Doing the wait before the first reading was weighed, and it would move the start of a frame of the renderer past the changes of the settings. Showing the car at the first reading was weighed too. It fits the traffic as well and is worse against the screen. Where the game evens out its frame time, the flag at `+0x34` of its clock, the time is left alone.
- **The time handed out with the cars stays the step's own**, since who reads it is not known and nothing drawn was found to need it.
- **What it gives, worked out from the launch.** Held against the moments the frames reached the screen, what a frame shows of the world is off by 2.31 ms today and by 1.93 with the fix (rms), by over 3 ms in 14.8 and 7.7 of 100 frames and by over 5 ms in 2.0 and 1.0. The car and the traffic no longer differ. What is left comes from frames that take longer or shorter to draw than the one before, which nobody knows ahead. A clock that follows the pace of the last eight frames gives 1.84, too little to add.
- **The fix's own code, run over the recorded launch.** Taken back by 3 ms, the car stands where the step before had it to 0.06 mm in the middle and 0.55 mm at most, over 100,323 steps. In each frame it stands within 1.0 mm of the line between the two steps around the frame's moment, where the game had it 24 mm off in the middle and 173 mm at most. The times said anew add up to the time that went by.
- **The wheels' own turning** stays on the whole step, 0.35 of a radian a step at speed, as the game has it. Nobody can see that on a wheel at speed.
- **Other players' cars** carry their speed and turning at the same places, written at `0x26751EE` as a blend of what came over the network. So they are moved like the player's. That is read and was not tried, and neither was a race against the game's own drivers, whose cars `0x2490B00` writes like the player's.
- **The second launch, with the fix,** 2026-12-25, 11:21 to 11:33, `logs/steps-2-20261225/`, two drives in free roam and a race with 28 cars at the Red Bull Ring. The camera stood 0.04 ms from the frame's moment in the middle, 0.93 without the fix, over 16,962 frames, and the whole steps are gone from its way, `logs/tools/steps7.py`. Against the moments the frames reached the screen 5.9 of 100 were off by over 3 ms, where whole steps would have made 13.1. In the race another car's speed gave its way to 0.06 mm in 99 of 100 steps, so the game's own drivers are moved rightly too. The owner named nothing out of place in either.
- **The owner sees no difference**, "that did not fix the issue". What he sees jump are traffic cars at 50 m and cars he touched, BUG-028 and BUG-013, which this never was to change.
- **The graphics change** left both clocks as they were. The time from frame to frame was more uneven after it, 2.67 against 1.68 ms, on one drive each way.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec, acked by the owner | | agent | done |
| 2 | A test build that writes down the clocks of each frame and the data of a few cars step by step, tests first | | agent | done |
| 3 | The owner's short drive with it | | agent | done |
| 4 | What moves with a car, what the traffic's clock needs, and the change to this spec | | agent | done |
| 5 | The fix, tests first | | agent | done |
| 6 | The docs and the gates green | | agent | done |
| 7 | The owner's two drives, without the fix and with it | | agent | done |
