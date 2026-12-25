---
name: BUILD-042-every-change-of-detail-takes-the-same-half-second-for-everything-the-game-draws
kind: build-spec
description: one fade by time in the two places where the game picks what version of a thing it draws, in place of a rule for each kind of model
updated: 2026-12-25
links: [build-specs/BUILD-041-a-house-fades-into-its-far-picture-instead-of-swapping-in-one-frame.md, bugs/BUG-031-houses-jump-to-a-finer-detail-with-no-blending-as-one-comes-closer.md, bugs/BUG-032-light-and-shadow-on-trees-and-houses-change-in-steps-as-one-comes-closer.md]
author: ecstra
editor: ecstra
status: dropped
branch: feat/one-fade-for-everything
born: 2026-12-25
done: 2026-12-25
---

## Goal

Nothing the game draws around a track changes its detail, appears or goes in one frame. Each such change takes about half a second, at any speed and for a house, a lamp, a hedge or a blade of grass alike.

## Behaviour

- One function says how long a fade is, from the distance of the change and the speed of the camera. Who fades is everything of a track but people, cars and the ground.
- One version stays whole while the other comes or goes pixel by pixel, so the picture is a mix of the two and neither is blurred.
- The stretch is what the camera covers in half a second. At 100 km/h that is 14 m, at 250 it is 35 m, and with the camera at rest it is almost nothing, so nothing stands half faded.
- It is applied in both places where the game picks what version of a thing it draws. For things that stand in many places that is the record each gets a frame, `0x212A650`, which the mod's own culling shader reads. For a thing that stands once it is the call of `0x2131DA0`, which the mod makes a second time with the other version and its share.
- A solid material can always fade. The mod readies it as the model is loaded, as BUILD-041 does.

## Edge cases

- Two fades that overlap. One version is whole at any place, as BUILD-041 read in the shader.
- A version that is not loaded. The game draws nothing for it, and the whole one stands.
- A jump of the camera, as after a reset or in a replay. The speed is held to what a car can do, so nothing fades across the map.
- Cars, people and the ground stay as they are. The ground has a way of its own, BUILD-026.
- **NVIDIA, AMD and Intel.** Only programs the game already runs.
- **6 to 24 GB.** A version is asked for some metres earlier than today, which is measured.
- **Any resolution.** The stretch does not depend on it.
- A build whose bytes differ. It stands down with one line.

## Out of scope

- The borders of the shadow's zones at 65, 179 and 650 m, the light that pops and the washed out far trees, BUG-032 and BUG-037. The zones come right after this.

## Decisions

- **Is this the best method?** BUILD-041 fixed the width per model and reached one of the ways things are drawn. A width in metres is a short time at speed, 0.18 s for grass at 100 km/h. What the eye sees is time, and engines that blend their steps do it over a set time. The game keeps nothing from frame to frame for each thing, so a true clock for each is not at hand. The camera's speed times half a second gives the same while one drives.
- **A clock of its own for each thing** was weighed. It would need a store on the card for 1.7 million places.
- **Another rule for single houses beside the one there is** was weighed and is what the owner called a monkey patch.
- **Going back to the version before the fade** stays open. The owner said so on 2026-12-25 at 18:54, and `0.5` is that version.
- **The weakest point** is the cost of grass, whose finest version is drawn farther out the faster one drives. The bench gave up to 0.7 ms for 9 m at a swap of 18. Should it cost too much, grass fades before its swap and not around it, so the finest is never drawn farther than today.
- **The next weakest** is that nobody has seen the blend in the game yet. So the first launch makes it four times as long, 2 s, which anyone can see. If houses and plants still pop in that one, the fade is dropped.

## Proof

- Tests first. The stretch over speeds and distances, a jump of the camera, both shares of a single house at each place around its swap, and its end.
- The bench with grass at the stretch of 100 and 250 km/h, for the cost.
- One launch with 2 s, the roof of BUG-036 at 0:35 and grass at the road read from the pictures, ten a second.
- One launch with half a second and one without, for the before and after and the frame rate.
- `brain gates` green.

## Changes

- 2026-12-25, 20:14, the owner's ack. "hmm.. so scrap this branch, new branch, and a global fade (exlcuding shadow and lighting?) We need for btoh of them tho? and dont forget, proper blending as well not just "blur, here you go"." So shadows and lighting get their own work on this branch, and the blend is judged up close for smear and grain before it counts as done.
- 20:15, "feel free to delete unusde branches here and remote". The branch of BUILD-041 goes. The one of BUILD-028 holds work that is nowhere else and stays until he says otherwise.
- **A thing's shadow does not fade with it yet.** The game's programs for the sun's shadow, 5 and 6, take no share, so a shadow needs a program of the mod's own. The borders of the shadow's zones come first, since they change every shadow at once.
- **An end fades in front of its place,** not past it, so the processor's own test lets nothing go early. A thing so starts to go half a second before it does today.
- **The swap of the painted houses twice as far away is dropped.** It was a rule for 23 houses. The fade alone has to do.
- **The first launch, 20:36, was void.** `logs/one-fade-2s-20261225`, development build c7269d8 with 2 s. Things that stand once blended in 225 draws of 25,000 frames, and the roof of BUG-036 still went from 53 to 76 between two pictures. The speed was read as 0. The two places in a view at `+0x1B8` and `+0x1C4`, taken for the camera now and a frame before, are the same place twice. That was read from the code around them and never held against a frame. The owner wrote "done. popin was still visible, but mght be better, 10% sure.", which says nothing of the fade.
- **The speed comes from the camera the replay test writes down,** which its pictures have proven, once a frame from the object the frame loop belongs to, `frame_moment/camera.rs`. A frame's way and its length do not fit to the last tenth, so an eighth of each frame's own speed goes into the one that is told. A camera set to another place keeps its speed.
- **The log says it the first time a camera drives,** with its speed and a stretch, so a launch that fades nothing is seen in its first minute.
- **The second launch, 21:03, faded and broke the picture.** `logs/one-fade-2s-b-20261225`, development build dbf0207 with 2 s. Things that stand once were drawn with a share in 804,315 draws. The owner at 21:13. "yeah rip this run. It might be wokring but i still notice flashes, textures are flashing, the fade is stuterring rather than smooth (like on off on off on on the roof and elsewhere) entire screen flashes at some points 9like a pixel noise cut into the entirescreen and blue so you can see the sky through the pixels everywhere through the ground including)."
- **A thing that stands once cannot fade by the game's own programs.** The vertex program for it hands on a `TRANSITION_FACTOR` of 1, whatever it is told, `logs/tools/findvs.py`. Its constants hold two places, flags and a box and no share. So both steps were drawn whole over each other and fought for each pixel. The roof of BUG-036 went 52, 73, 62, 67, 67, 62, 60, 71 in tenths of a second where the finer step should have come from nothing. The share at `+0xB4` of its place goes somewhere else.
- **The sky through the ground is not explained.** It is in none of the 1,450 pictures as far as `logs/tools/skyholes.py` finds. He saw it in the run for the speed.
- **What is left for houses.** A program of the mod's own for each of the 33 forms of the vertex program, or a single house handed to the game as a thing in many places with one place, whose program does read a share. Neither is looked into.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | done |
| 2 | The stretch by speed, tests first | | agent | done |
| 3 | The record of things in many places, tests first | | agent | done |
| 4 | The second draw of a thing that stands once, tests first | | agent | done |
| 5 | The sun's shadow | | agent | pending |
| 6 | The launch with 2 s, and the decision whether the fade stays | | agent | pending |
| 7 | The launches with half a second and without | | agent | pending |
| 8 | The rule per model taken out, the docs and the gates green | | agent | pending |

