---
name: BUILD-036-a-traffic-car-that-comes-near-again-stands-on-the-ground-it-is-on
kind: build-spec
description: the game sets a traffic car that comes within 50 m again on the ground of its last visit for one frame, and the mod has it wait for the new answer
updated: 2026-12-25
links: [bugs/BUG-028-cars-and-houses-flash-in-other-places-more-often-after-a-graphics-change-and-at-low-frame-rates.md]
author: ecstra
editor: ecstra
status: closed
branch: fix/things-that-jump-out-of-place
born: 2026-12-25
done: 2026-12-25
---

## Goal

In free roam traffic cars jump up or down by up to a metre for one frame, some 50 m ahead. After this they drive on.

## Behaviour

- A traffic car that comes within 50 m is set on the ground by an answer about the ground it is on now. Until that is there, one frame as a rule, it stands at the height of its own way, as it does farther off.
- A car that stays within 50 m is set on the ground in every frame as today.
- The log has a line at the end of a session with how many old answers were held back.

## Edge cases

- A car near for the first time. It has no old answer, and nothing changes.
- An answer that comes late, as in a stutter. The car stays on its own way until it is there, and the first 10 m blend it in, so the step is small.
- A car right at 50 m that goes in and out. Each time in it waits for a new answer.
- Two players in one world, or a photo camera. The 50 m go by the camera, as the game has it.
- A car that goes and another that gets its number. The number is new to the mod as well once it was away.
- **The card, its memory and the resolution** change nothing, since it is worked out before anything is drawn. A low frame rate makes the one wrong frame last longer, so it helps most there.
- A game build whose bytes differ. The fix stands down with one line.

## Out of scope

- Cars that drop when touched, BUG-013, and things that fall through the ground, BUG-033.
- Cars that drive sunk or float all the while, where the ray misses the road's top.

## Decisions

- **Is this the best method?** The cause is read from the exe and held against seven jumps in a recording, BUG-028. The game keeps the last answer of every car and asks for no new one beyond 50 m. The mod stands at the two places where an answer is written, `0x989200`, and looked up, `0x9BAF8D`, both under the game's own lock. It has the look up find nothing where the answer is older than the car's coming near.
- Raising the 50 m to several hundred was weighed. It is one number in the game's memory and moves the jump out of sight, and it leaves the fault. It also asks for ground where the game has none solid yet.
- Switching the setting on the ground off was weighed. Cars would then sink and float near the player, which is what the game has it for.
- Taking the old answer away as a car leaves the 50 m was weighed. It does the same and would change the game's own list from the mod.
- **The weakest point** is how a car's number is used again, which is not read. The mod goes by when it last saw a number near, so an old number comes back as a new car.

## Proof

- Tests over made up answers, a car that stays, one that leaves and comes back, one whose answer is late, and two cars at once.
- `brain gates` green.
- One launch by the owner, two drives in free roam. `logs/tools/jumps13.py` found 8 cars that jumped in the last one, and none may be left at 50 m.

## Changes

- 2026-12-25, 12:13 to 12:19, the first launch with it, `logs/ground-snap-1-20261225/`. Of 75 cars that crossed 50 m none jumped by over 2 cm, where 21 of 173 had in the three drives before, 12 of 100. **It proves little all the same.** The log counts one car that came near again, whose old ground was held back. The owner drove 13.9 km out and never over the same stretch twice, `logs/tools/roam1.py`, so there were hardly any cars to come back. In the drives with the jumps he had turned around. So a drive with turns in it is still owed, and it goes with the next launch.
- 2026-12-25, 12:44 to 13:17, the second launch, `logs/turns-1-20261225/`, with three rounds of the same road out and back. **25 cars came near again, and the old ground of all 25 was held back**, as the log says. None of the 71 crossings of 50 m jumped by over 2 cm. The jumps left are 10 cm, up, within 11 m of the camera and of slow cars, which is the kick a touched car gets, BUG-013. The owner still sees cars jump, so what he sees is something else, and the search goes on in BUG-028.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec, acked by the owner | | agent | done |
| 2 | The two places in the game with their bytes, and the rule, tests first | | agent | done |
| 3 | The docs and the gates green | | agent | done |
| 4 | The owner's drive | | agent | done |
