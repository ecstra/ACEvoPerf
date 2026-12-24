---
name: BUILD-025-textures-on-the-screen-get-their-room-first
kind: build-spec
description: the texture streamer serves what the graphics card shows before anything else and promises only the room there is, so ground, signs and cars near the player come in sharp without more memory
updated: 2026-12-24
links: [bugs/BUG-021-the-old-tarmac-car-parks-in-free-roam-stay-blurry.md, bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md, docs/systems/texture-streamer.md]
author: ecstra
editor: ecstra
status: draft
branch: fix/textures-that-never-sharpen
born: 2026-12-24
---

## Goal

In free roam 17 of 100 pixels the graphics card reports show a texture coarser than it should be, and 27 textures a second are short of their detail. The game has the room, and gives it to the wrong ones. After this what is on the screen comes in sharp first, with the same memory.

## Behaviour

- The game's texture streamer asks once a second for every level of every texture near the camera, sorts the asks by a rank and grants them until its room is used up. The mod changes the ranks before the game sorts them. Everything else stays the game's own.
- **What the card reports comes first.** A texture the card saw in the last 60 frames gets the levels it needs there, right behind the coarser levels of the player's own car. Today it ranks below road textures 300 m behind the camera.
- Levels finer than the card needs keep the rank the game gives them.
- **What the card cannot report goes by its real distance, the nearest first.** The fire truck and the hotel sign are such things. Today everything within about 50 m has one and the same rank, and chance decides.
- **The game promises only the room there is.** It counts out what textures that ask for nothing still hold, 65 to 130 MB in the recording. Today it promises that room too, the loads stop short, and 70 to 170 MB of what was promised never comes.
- One log line says the textures on the screen come first, or why not. The summary at exit says how many asks were moved up and how much room was already taken.

## Edge cases

- A menu, the garage or a loading screen, where the card reports nothing. Every rank stays as it is.
- Another track or a race. The same rule holds, since the streamer is the same.
- The camera turns away and back. A texture keeps its place for 60 frames after it was last seen, as the game counts it, and stays loaded after that as long as nothing else needs the room.
- A texture whose shader never reports, such as the player's car. It keeps the game's rank, or goes by distance where the game has it so.
- A small pool, 512 MB on a 6 GB card after a graphics change. The rule matters most there, and what is on the screen still comes before the road behind.
- A card with 8 to 24 GB, where all of it fits. The ranks no longer decide anything, and nothing changes.
- Another resolution or another DLSS mode. The card reports the detail its own pixels need, so 4K asks for more by itself.
- NVIDIA, AMD and Intel. The work is on the processor alone, inside the game's own list.
- A game build whose places or bytes differ. Nothing is changed, with one line.
- Proton. No call into Windows is added.

## Out of scope

- The 468 MB of the player's own car, nearly half of all the room, with the driver's shoes and the seats at their finest from outside too. It is the next piece, and what it frees goes to the things the card cannot report.
- A bigger texture pool.
- Textures that slide sideways as they sharpen, BUG-008.
- Reports from the shaders that give none today.

## Decisions

- **Is this the best method?** The cause was recorded on 2026-12-24 in session `textures-1-20261224`, every texture and every ask once a second over the owner's drive. The old tarmac was asked for at rank 24,751 where the last granted ask had 24,800, while road textures the card did not see held 35,000. The fire truck beside the car was promised a finer level for 16 s and never got it. So the order and the count are wrong, and both are put right where they are made.
- The same recording was played through the new rule on paper. With the game's own promise 5.7 of 100 pixels are short, 14.8 once the room is counted honestly, and 0.2 with what the card sees put first. As loaded in the game it is 17.2.
- A bigger texture pool was weighed. It hides the fault on this laptop and not on a smaller card, and more of it would go to the road behind the camera.
- Changing the game's table of ranks was weighed. It is seven numbers in memory and no hook. It cannot tell a road on the screen from one behind it, so either both win or both lose.
- Dropping the asks for what is off the screen was weighed. A turn of the camera would then show everything coarse for a second. Ranking them lower keeps them where there is room.
- A streamer of the mod's own was weighed. It would have to load, map and free every texture for a gain the order alone gives.
- **The weakest point** is that the card reports one pixel in 256. A small thing on the screen may go unreported for a while, a thin pole or a far sign. The game keeps a report for 60 frames, which covers most of it, and what is not reported still goes by distance as today.

## Proof

- Tests of the rule, for a texture on the screen, one finer than needed, one off the screen, one that never reports, two at different distances, and the room that is already taken.
- A test over a recorded pass, that the new order grants every ask the card needs.
- `brain gates` green.
- A pass of the replay with the recorder. Pixels short of their detail fall from 17 of 100 to below 2, no promise stays open for more than 3 s, and the frame rate is the same.
- By eye, the ground after the forest crash, the hotel sign and a truck beside the car.
- What only other machines can show is a pool of another size, TODO-018.

## Changes

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The place in the game where the asks are sorted, the real distance of each and the count of the room | | agent | pending |
| 2 | The tests of the rule and of a recorded pass | | agent | pending |
| 3 | The rule | | agent | pending |
| 4 | The hook, the feature and its log lines | | agent | pending |
| 5 | The docs, BUG-021 and BUG-002 | | agent | pending |
| 6 | The gates green | | agent | pending |
| 7 | The owner's pass and drive | | agent | pending |

