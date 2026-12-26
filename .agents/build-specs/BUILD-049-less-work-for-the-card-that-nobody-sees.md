---
name: BUILD-049-less-work-for-the-card-that-nobody-sees
kind: build-spec
description: in the view from behind the car the card draws the world behind it 60 times a second for mirrors of 25 by 13 pixels, 0.9 ms of each frame, so they are drawn 20 times a second there, by the game's own plan and with its own smoothing
updated: 2026-12-26
links: [plans/free-roam-at-80-fps.md, docs/systems/how-the-game-draws-the-car-s-mirrors.md, docs/research/what-is-left-after-the-hidden-triangles.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/less-work-for-the-card
born: 2026-12-26
done: 2026-12-26
---

## Goal

The card is the limit of a drive, 14.6 ms a frame on 2026-12-26 at 16:15 where 80 fps allow 12.5. In the owner's view from behind the car it draws all of the world behind him into a picture of 768 by 192 for mirrors that are 25 by 13 pixels each, and that takes 0.9 ms of every frame. He had said so at 14:00, "it was in "view" just not "visbile" what the mirror was doing since its that small". After this the card does that work a third as often there, and nothing changes in the driver's seat. He agreed to the bundle for the card at 15:58 and 16:20.

## Behaviour

**Far mirrors take turns**, crate `acevo-far-mirrors`, in every build.

- The game plans once a frame how many mirrors it draws, 60 a second in all. Where the nearest mirror is 3 m or more from the camera, the mod has it plan with 20 a second.
- In the driver's seat, on the bonnet or wherever a mirror is nearer than that, the game's own number stays.
- In a frame without a new picture the mirrors show the last one, moved along by the game's own smoothing step, as they do today above 60 fps.
- A lower number of the game's own is never raised, and its settings for the mirrors stay what they are.
- The log says once from how far away the mirrors are seen when it first happens, and once where the distance makes no sense. The summary says in how many frames they were far and how many of those drew them, from which distances, and in how many the game had its own way and why.

**Keys of a test build.** Ctrl+Shift+F6 has this fix take turns of 4 s.

## Edge cases

- The camera moves from the seat to the view behind the car and back. The number goes by each frame's own distance, so it changes with the first frame.
- Mirrors turned off, or a car with none. There is no mirror to measure, so nothing changes.
- Several mirrors, the setting for multi. The nearest one decides for all, and the game shares its number among them, which stays where it is lower.
- The camera's place or a mirror's makes no sense, 100 m or more or no number. The game's own number stays.
- On foot beside the car. Near mirrors are drawn as always.
- More or fewer frames a second, 30 to 240. The plan goes by time, so it is 20 a second at any rate.
- A replay draws no mirrors at all.
- An AMD, Intel or NVIDIA card, 6 to 24 GB, any resolution, and Proton. Nothing here is the card's. At 4K a mirror has four times the pixels and the same size to the eye, so the rule goes by distance and not by pixels.
- A build of the game whose bytes differ. It stands down with one line.

## Out of scope

- Fewer or simpler things in the mirrors.
- The reflection on the car's paint, which is large in this view and already drawn at a lower rate.

## Decisions

**Is this the best method?** Yes, by what was read and measured on 2026-12-26.

- **The cause.** The game leaves the mirrors out only where its camera is of a kind with none. Its view from behind the car counts as one with mirrors, and nothing asks how large they are.
- **The place.** The game's planner already gives some frames no mirror, so the drawing, its culling and the smoothing all know such a frame. All the mod changes is a number. How that works stands in the page on the mirrors under the systems.
- **Not left out altogether.** The glass would stand still or go dark, and a mirror can be looked at.
- **Not the game's setting for every other frame.** It holds in the driver's seat too, where the mirrors are what a player looks at, and a setting is never shipped as a fix.
- **Not a smaller or simpler picture.** The work is the corners of the world and not the pixels.
- **Tried for the same bundle and dropped, in the lab.** A leaner program for the test of leaves in the depth step, near leaves before far ones, draw commands with nothing in them, and fewer commands from the mod's own check. None won 0.1 ms, `docs/research/what-is-left-after-the-hidden-triangles.md`.
- **The weakest point** is the picture between two drawings, up to 50 ms old. The smoothing moves it along, and at 25 by 13 pixels nobody has seen it yet, which the owner's drive has to show.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The rule and its tally, with tests | | agent | done |
| 2 | The hook at the plan, with tests | | agent | done |
| 3 | The owner's drive with turns | | agent | done |

## Changes

- **2026-12-26, 17:05, the distance.** In the owner's drive of 16:50 to 16:55, `logs/mirrors-1-20261226/`, the rule held in 278 of 17,938 frames and the mirrors were drawn in some 85 of 100 all the way, so the drive proves nothing. What the first hook read as the camera's place is a shift the game adds to it, zero as a rule, so the distance was the one to the middle of the world. And the mirror's place it read is where the mirror's own picture is drawn from, 2.5 m off the mirror. Both were read again in the exe, at `0x20288A7` to `0x20288EA`, and in a full copy of the game's memory of 2026-12-22. The camera's place comes from the view the game draws from now, with the shift on top, and a mirror's from its own place on the car and the car's matrix. For that the hook stands one call further out, at `0x202837C`.
- **The log says why.** The summary splits the frames in which the game had its own way into those with a mirror near, those with a distance that makes no sense, those without a mirror and those of a test, since the first drive's line could not tell them apart.

## Proof

- The rule and the hook are tested against stand ins for the game's planner and its mirrors.
- The drive's log names the distance of the mirrors, and the turns show the mirrors' steps on the card at a third and the frame shorter.
- **Proven in the owner's drive of 2026-12-26, 17:19 to 17:23**, `logs/mirrors-2-20261226/`, test build `a6f5bd8`, no crash. From behind the car the mirrors were 5.6 m and more away and drawn in 28 of 100 frames with the fix and in 84 without. In 38 turns there the pictures took 0.22 ms a frame in place of 0.69 and the smoothing 0.23 in place of 0.10. The card was busy 0.29 ms less a frame against the turns beside it, give or take 0.10, less in 25 of 36, and the frame rate was 72.2 against 71.1. In the driver's seat the mirrors were drawn as often with the fix as without, in 1,362 frames.
- **Seen again with another car**, 17:30 to 17:34, `logs/mirrors-3-20261226/`, a small open car whose mirrors show more from behind. In 30 turns there the card was busy 0.36 ms less a frame, give or take 0.12, less in 22 of 28, and the frame rate was 73.2 against 71.8.
- **Half of what was hoped for.** The estimate was 0.6 ms. The game's smoothing takes 0.23 ms more in each frame without a new picture, which nobody had measured before.
- While the world loaded the distance was 6,320 m for 658 frames, since the car was not placed yet, and the mod stood aside as it should.
