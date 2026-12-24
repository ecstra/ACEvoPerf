---
name: BUILD-029-detail-of-the-player-s-car-that-nobody-sees-gives-its-room-to-the-world
kind: build-spec
description: the driver's clothes, the dirt and damage maps and the cloth patterns of the player's car stay at 1,024 texels until everything else has its detail, which frees about 190 MB of the texture pool
updated: 2026-12-24
links: [bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md, build-specs/BUILD-025-textures-on-the-screen-get-their-room-first.md, docs/systems/texture-streamer.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/hidden-car-detail-gives-way
born: 2026-12-24
done: 2026-12-24
---

## Goal

The player's own car holds 468 MB of the 950 MB the texture streamer has to share out, at every moment and in every view. About half of that is detail nobody sees. A driver's suit at 4,096 texels with his gloves, shoes and face, the maps for dirt and damage of a clean car, and the patterns of cloth and noise. After this that detail gives its room to what is around the car, with the same memory in use.

## Behaviour

- The mod already sorts what the streamer's textures ask for into twelve places, BUILD-025. One place is split in two. Levels of the player's car finer than 1,024 texels stay where they are for its paint, rims, tyres, lights, inside and glass. For the four kinds below they come after what the card never reports up to 1,024 texels.

| Kind | How it is told, by the texture's path | Held now |
|---|---|---|
| The driver and what he wears | under `content\characters\` | 159 MB |
| Dirt and damage, but for the glass and the windshield | `\damage_dirt\` under `content\cars\` | about 50 MB |
| Alcantara and noise patterns | `\textures\alcantara\`, `\textures\noise\` under `content\cars\` | 97 MB with a few other cloths |

- Up to 1,024 texels all of it keeps the place it has, so nothing of the car gets coarser than that for it.
- Where there is room for everything, all of it loads at its finest as before.

## Edge cases

- The view from inside. The gloves and the wheel's alcantara are near the eye there. They keep 1,024 texels, half of what a glove has and a quarter of the alcantara's. The owner looks at it from inside in the proof.
- A dirty or damaged car. The maps are drawn then and stay at 1,024 texels where room is short. Looked at in the proof after a crash.
- The garage, the showroom and the photo mode, where the car fills the screen. There the pool is half empty, so everything loads at its finest.
- A replay with cameras close to the driver. As in the garage where there is room, and 1,024 texels where there is none.
- A small pool. The rule matters most there. Every card has at most 1,433 MB today, so it helps on 24 GB too. A pool with room for everything never comes to it.
- Another resolution. At 4K the car covers twice the pixels each way, and its paint keeps its place for that reason. 1,024 texels of a suit still are more than the pixels it covers from behind.
- Other cars, traffic and people at the road are none of the player's car and keep their places.
- A path that cannot be read. The texture counts as one of the car's visible ones.
- NVIDIA, AMD, Intel and Proton. The work is on the processor alone, inside the game's own list.
- A game build whose places or bytes differ. Nothing is changed, with one line, as today.

## Out of scope

- The 280 MB of car pictures of the car selection page, BUG-022, which is the next piece.
- Taking the inside of the car away while it is seen from outside, and the other way round. It is 23 MB here.
- A pool of many blocks, TODO-023.

## Decisions

- **Is this the best method?** What the car holds was listed on 2026-12-24 from session `pieces-1-20261224`, 256 textures. Eleven of them at 4,096 by 4,096 make 246 of 586 MB, counted at a byte a texel. Nine of the eleven are of the four kinds.
- Five orders were played through the asks of two recorded drives, 90 seconds each, `logs/tools/car_orders.py`.

| Order, on the drive of 18:30 | The car holds | Unreported textures at 1,024 texels or more | Its paint and rims at 4,096 |
|---|---|---|---|
| As it is now | 467 MB | 5 of 100 | 23 of 100 |
| **The four kinds after the unreported ones** | 279 MB | 28 of 100 | 23 of 100 |
| Its 4,096 levels too | 229 MB | 35 of 100 | 3 of 100 |
| All of it finer than 1,024 | 187 MB | 41 of 100 | 3 of 100, and 67 at 1,024 |
| The four kinds last of all | 274 MB | 29 of 100 | 23 of 100 |

- On the drive of 21:11, in a pool of 1,264 MB, the chosen order takes the car from 468 to 385 MB and the unreported textures at 1,024 from 25 to 40 of 100. There the rest had less to ask for, so more of the car stays.
- The pixels the card reports short of their detail do not change in any order, 0.2 of 100 on paper.
- A fixed limit on these textures was weighed. It would hold on a card with room for all too, and would need one number for each resolution. A later place needs none.
- Going by the view was weighed. It gives little more, since the four kinds are the bulk in both views, and a switch of the view would show coarse textures for a moment.
- Having the card report the car's textures was weighed. The car's shaders give no reports, and each of them would have to be changed.
- **The weakest point** is that the kinds are told by names the game's makers chose. A car whose folders differ gives up less, never more than it should. The loads go from 52 to 76 MB a second on paper, since the freed room is filled as the car drives. The proof looks at how late textures come and at the frame rate.

## Proof

- Tests of the places, one for each kind and one for each thing of the car that must not give way, with real paths of three cars.
- `brain gates` green.
- A drive on the road between the two roundabouts and to the Ringwerk, held against `ground-after-20261224` by place. The car's paint looks the same, more of the world is sharp, the frame rate is the same and no more pixels are short.
- By eye the driver from outside, the gloves and the wheel from inside, and the car after a crash.

## Changes

- 2026-12-24, 21:35, the owner's word. "and what about car dirt, dust, etc...? build fuill and i can run the replay." The dirt on the windows and the windshield lies in the same folders and one looks through it all the time, so glass is left out. As built the car goes from 467 to 298 MB on the drive of 18:30 and from 468 to 390 MB on the one of 21:11, `logs/tools/car_orders_built.py`. Unreported textures at 1,024 texels or more go from 5 to 26 of 100 and from 25 to 39.
- The line of the summary was dropped. The streamer's asks do not carry what a texture holds, and the recorder of a development build already writes every texture down.
- The proof was planned with a shorter replay, the owner's idea. He then chose the usual one of five minutes, since `pieces-1` has a whole pass of it with the version before.
- 2026-12-24, 21:41 to 22:02, the owner's launch, `logs/car-1-20261224/`, held against `pieces-1` and `order-3` over the same replay.

| Over the replay | Before | Now |
|---|---|---|
| Frame rate, slowest of 100 | 72.0 and 47.9 | 71.9 and 47.3 |
| Pixels short of their detail | 2.6 of 100 | 1.7 of 100 |
| Textures short, a second | 5.7 | 3.7 |
| Unreported textures at 1,024 texels or more | 14 of 100 | 29 of 100 |
| Textures that waited over 10 s | 547 | 196 |
| The four kinds of the car hold | 333 MB | 87 MB |

- The pool had 1,264 MB in place of 1,224, which helps a little of that. The detail in all 153 pictures is 6.58 in place of 6.54, and around the car 5.25 in place of 5.23. The forest floor at 1:06 is blurry and is so in one pass of the morning too, `pass-3`, `replay-2`. Two seconds before and after it is sharp in all.
- Free roam ran at 67.1 and 68.9 fps on average, with 28 seconds at 80 or more.
- The owner from inside, `glove-light.webp`. "light on gloves look wierd... idk if it was happening before as well or not..." The glove is sharp in his picture. Its maps were at 1,024 texels at 21:56 and at 2,048 at 21:58. At 22:07 he looked at it with the version before. "Just as wierd." So this rule has no part in it, BUG-029.
- A pass of the streamer took the mod 80 ms at the longest, 8 to 34 in the launches before. It runs on a loading thread, and why this one was longer is not looked at.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | done |
| 2 | The path of a texture in the pass, and the kinds, with their tests | | agent | done |
| 3 | The places, with their tests | | agent | done |
| 4 | The docs | | agent | done |
| 5 | The gates green | | agent | done |
| 6 | The owner's drive | | agent | done |

