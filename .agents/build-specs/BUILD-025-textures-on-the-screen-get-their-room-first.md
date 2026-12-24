---
name: BUILD-025-textures-on-the-screen-get-their-room-first
kind: build-spec
description: the texture streamer serves what the graphics card shows before anything else and promises only the room there is, so ground, signs and cars near the player come in sharp without more memory
updated: 2026-12-24
links: [bugs/BUG-021-the-old-tarmac-car-parks-in-free-roam-stay-blurry.md, bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md, docs/systems/texture-streamer.md]
author: ecstra
editor: ecstra
status: closed
branch: fix/textures-that-never-sharpen
born: 2026-12-24
done: 2026-12-24
---

## Goal

In free roam 17 of 100 pixels the graphics card reports show a texture coarser than it should be, and 27 textures a second are short of their detail. The game has the room, and gives it to the wrong ones. After this what is on the screen comes in sharp first, with the same memory.

## Behaviour

- The game's texture streamer asks once a second for every level of every texture near the camera, sorts the asks by a rank and grants them until its room is used up. The mod changes the ranks before the game sorts them. Everything else stays the game's own.
- The asks fall into twelve places, served from the first to the last. Where nothing else is said the coarser levels of a place go before the finer ones, and equal levels go by the game's own rank.

| Place | What |
|---|---|
| 1 | The coarsest level of everything, which the game never gives back anyway, by the place of the next level the texture lacks |
| 2 | The player's own car, up to 512 texels |
| 3 | **What the card saw in the last 60 frames, up to the detail it needs there** |
| 4 | The player's own car, up to 1,024 texels |
| 5 | What the card never reports, up to 512 texels |
| 6 | The rest of the player's own car, by the game's rank |
| 7 | One level more than the card needs, for what comes nearer |
| 8 | What the card saw in the last 600 frames, up to the detail it needed |
| 9 | What the card never reports, up to 1,024 texels, by the game's rank |
| 10 | The rest of what it never reports, by the game's rank |
| 11 | What the card saw longer ago, up to the detail it needed, the latest first |
| 12 | What is finer than the card needs or needed, by the game's rank |

- The fire truck and the hotel sign are things the card never reports. Today they come behind road textures of any distance and behind levels nobody can see, and stay at their coarsest.
- **The game promises only the room there is.** It counts out what textures that ask for nothing still hold, 65 to 130 MB in the recording. Today it promises that room too, the loads stop short, and 70 to 170 MB of what was promised never comes.
- One log line says the textures on the screen come first, or why not. The summary at exit says how many of the asks were for what the screen needs, how much room was already taken and how long a pass took the mod at most.

## Edge cases

- A menu, the garage or a loading screen, where the card reports nothing. The car's and the unreported places are all there is, and with room for all of it nothing changes.
- Another track or a race. The same rule holds, since the streamer is the same. The other cars never report, so each comes in at 512 texels before any of them gets more.
- The camera turns away and back. A texture keeps its place for 60 frames after it was last seen, as the game counts it, holds place 8 for ten seconds at 60 frames a second, and stays loaded after that as long as nothing else needs the room.
- A finer level of a texture never comes before a coarser one of the same texture, whatever its place, since the game adds their tiles up in that order.
- A small pool, 512 MB on a 6 GB card after a graphics change. The rule matters most there. What is on the screen comes before the finest of the car, which goes down to 1,024 texels where it has to.
- A card with 8 to 24 GB, where all of it fits. The ranks no longer decide anything, and nothing changes.
- A pass whose textures cannot all be read. Its ranks and its room stay the game's own, with one line in the log.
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

- **Is this the best method?** The cause was recorded on 2026-12-24 in session `textures-1-20261224`, every texture and every ask once a second over the owner's drive. The old tarmac was asked for at rank 24,751 where the last granted ask had 24,800, while road textures the card did not see held 35,000. The fire truck beside the car was promised a finer level for 14 s and never got it. So the order and the count are wrong, and both are put right where they are made.
- The same recording was played through the new rule on paper. With the game's own promise 5.7 of 100 pixels are short, 14.8 once the room is counted honestly, and 0.2 with what the card sees put first. As loaded in the game it is 17.2.
- The places above were found by playing 487 seconds of the recording through seventeen orders. What the card needs in one second and has not got from the second before falls from 17 to 23 of 100 pixels to 5. Unreported textures at their coarsest fall from 51 to 60 of 100 to 13, the fire truck goes from 256 texels to 640 on average, the car keeps all of its 468 MB, and as much is loaded a second as today. With 710 MB less room the same order takes the pixels short from 58 to 62 of 100 to 21 to 46.
- Serving only the first two places, the car and the screen, was weighed. It gives the screen as much and leaves the truck and the sign as they are.
- A bigger texture pool was weighed. It hides the fault on this laptop and not on a smaller card, and more of it would go to the road behind the camera.
- Changing the game's table of ranks was weighed. It is seven numbers in memory and no hook. It cannot tell a road on the screen from one behind it, so either both win or both lose.
- Dropping the asks for what is off the screen was weighed. A turn of the camera would then show everything coarse for a second. Ranking them lower keeps them where there is room.
- A streamer of the mod's own was weighed. It would have to load, map and free every texture for a gain the order alone gives.
- **The weakest point** is that the card reports one pixel in 256. A small thing on the screen may go unreported for a while, a thin pole or a far sign. The game keeps a report for 60 frames, which covers most of it, and what was seen before keeps a place of its own.

## Proof

- Tests of the rule, one for each place, one that a finer level never comes before a coarser one, and one of the room that is already taken.
- A test over a pass made up in the shape of the recorded ones, that the new order grants every ask the card needs, the truck its first levels and the car all of its own.
- `brain gates` green.
- A pass of the replay with the recorder. Pixels short of their detail fall from 17 of 100 to below 2, no promise stays open for more than 3 s, and the frame rate is the same.
- By eye, the ground after the forest crash, the hotel sign and a truck beside the car.
- What only other machines can show is a pool of another size, TODO-018.

## Changes

- 2026-12-24, 15:30. The agreed plan had what the card cannot report go by its real distance. The game does not keep one. It holds the finest model step the main view draws of each mesh and takes 0, 50, 200, 500 m and so on for it, `0x21842E0`. So those things go by how fine a level is instead, everything a little before anything in full, and what is known to be off the screen or finer than needed makes the room. That is why finer levels no longer keep the game's rank.
- 2026-12-24, 15:52, after the first launch, `logs/order-1-20261224/`, where the owner saw his own car blurry at 15:47. All of the car was granted and 12 of 100 of its textures never loaded. Two mistakes of the first version did that. It took the idle tiles off the whole room, which the loads are held against too, so they counted twice. And it gave every coarsest level the same rank, whose order is the order of the loads, so chance decided what was left out. Now the idle tiles come off the granting alone, the coarsest levels go by what their texture lacks, and the rest of the car moves up two places.
- The check on paper had left the game's loading out. It has it now, with its order, its limit and the 2 s before a drop. For the game as it is it gives 15.7 and 17.9 of 100 pixels short over the replay and the drive, where 14.7 and 20.2 were measured, and for this version 1.9 and 2.7, with all of the car at its finest. The numbers under Decisions are from before that.
- 2026-12-24, 16:00 to 16:24, the second launch, `logs/order-2-20261224/`, a whole pass of the replay and 11 minutes of free roam. The owner's car stayed at its finest in the replay. Not ready to merge.

| Measured | Before, `textures-1` | Now, `order-2` |
|---|---|---|
| Pixels short of their detail, replay | 14.7 of 100 | 4.3 and 5.2 of 100 |
| Pixels short of their detail, drive | 20.2 of 100 | 7.6 of 100 |
| Unreported textures at 256 texels, replay | 59 of 100 | 20 and 23 of 100 |
| Unreported textures at 256 texels, drive | 74 of 100 | 19 of 100 |
| Promised and not loaded, replay | 117 MB | 55 and 56 MB |
| Drops below what the screen needs, replay | 3.6 a minute | 15.5 a minute |
| Drops below what the screen needs, drive | 5.2 a minute | 27.1 a minute |
| Frame rate, replay | 72.5 | 72.1 |

- The drive had about 280 MB less room, since the car selection page had filled it, BUG-022. With that the fire truck reached 512 texels of 2,048 and the car lost some of its finest levels, 6.6 a minute.
- **The drops are the rule's own fault.** What the card needs of a texture changes from frame to frame, since it reports one pixel in 256, and the rule follows each change. With the car standing at 16:14:05 to 16:14:27 the needed level of `gravelblack2_4x4_albedo` read 1, 1, 2, 1, 1, 2, 1, 2, 4, 4, 4, 1 and so on.
- **The card's word is too low for the ground.** The ground's shader takes the larger of the two directions' spans, `ps_65_279ad419031c`, while the game filters along that one, 8 times at the owner's high setting. So a surface at a flat angle needs up to three levels more than reported. That fits the grass that never got sharp at 256 texels.
- 2026-12-24, 16:45, on the owner's "Build both". The rule keeps the most each texture needed in its last eight passes on the screen, and gives it two levels more. `needs.rs` has it. The places stay as they are, and the summary still counts the card's own word.
- Checked on paper with the loading and with the card's jumps in it, where a pass never knows the second it is measured by. That gives the first version 4.1 of 100 pixels short and 14.1 drops a minute over the replay, where 4.3 to 5.2 and 15.5 were measured. The new version gives 1.7 and 6.2, over the drive 2.2 and 3.2. Of the pixels that would show two levels more, 23.5 of 100 lack them in the plain game over the replay, 25.5 with the first version and 4.6 now. With 300 MB less room it is 62.7 in the plain game and 6.1 now, and 12 of 100 of the car's textures go down a level.
- The ground came up through the road in that drive, BUG-004, which is older than this branch.
- 2026-12-24, 16:58 to 17:13, the third launch, `logs/order-3-20261224/`, a whole pass and 2.4 minutes of free roam, without the car selection page.

| Measured | Before | Second launch | Third launch |
|---|---|---|---|
| Pixels short of their detail, replay | 14.7 of 100 | 4.3 and 5.2 | 2.2 and 2.3 |
| Pixels short of their detail, drive | 20.2 of 100 | 7.6 | 2.7 |
| Drops below what the screen needs, replay | 3.6 a minute | 15.5 | 7.8 and 7.4 |
| Drops below what the screen needs, drive | 5.2 a minute | 27.1 | 8.0 |
| Unreported textures at 256 texels, replay | 59 of 100 | 20 and 23 | 24 and 25 |
| Promised and not loaded, replay | 117 MB | 55 and 56 | 45 and 48 |
| Frame rate, replay | 72.5 | 72.1 | 72.0 |
| Slowest frame of 100 on average, replay | 49.2 | 48.5 | 48.3 |

- The frame rate goal of the proof is met. The pixels short are just above its 2 of 100. The one that no promise stays open for more than 3 s is not, since the textures last in line wait as long as new ones come into view.
- The owner saw a highway sign blurry at speed and sharp once he came back. It is `signs_albedo.texture`. In the approach at 17:12:54 the game asked for its coarsest alone, a second later for all, and it was there at 17:12:56. So it takes 1 to 2 s from the first look, 45 to 90 m at 160 km/h, since a pass runs once a second. When it left the view it went back to its coarsest within 2 s, though there was room.
- The test over a recorded pass runs over a made up one, since nothing of the game's content enters the repository.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The place in the game where the asks are sorted, the real distance of each and the count of the room | | agent | done |
| 2 | The tests of the rule and of a recorded pass | | agent | done |
| 3 | The rule | | agent | done |
| 4 | The hook, the feature and its log lines | | agent | done |
| 5 | The docs, BUG-021 and BUG-002 | | agent | done |
| 6 | The gates green | | agent | done |
| 7 | The owner's pass and drive | | agent | done |

