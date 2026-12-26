---
name: free-roam-at-80-fps
kind: plan
description: take free roam from a median of 18.4 ms to 80 fps on the reference machine with the picture unchanged, one measured fix at a time
updated: 2026-12-26
links: [docs/research/ranked-methods-for-free-roam.md, docs/research/free-roam-frame-capture-2026-12-22.md, plans/rust-rewrite-for-0-10.md]
author: ecstra
editor: ecstra
status: open
by: owner
born: 2026-12-22
---

## Why

The owner set the target on 2026-12-22 in these words.

- "If forza horizon 6 cn run at 80 fps at highest graphics (except texture) on my machine while looking that much better with no stutters, no way im accepting this to run at low 50s to 60s looking that bad. We can rehaul anything and everything if needed."
- "We need OVER optimization if possible. Not just occlusion"
- "Just ensure you follow best practices"
- "\"80.\" stable 80, not average. so ensuring it doesnt dip in heavy areas as well right?"

On 2026-12-25 at 21:24 he made the target sharper. "A stable 80 FPS with traffic is what I need (not dropping below 70 in the toughest areas, Ive seen the game go upto 90 in some areas so its definitely possible with a few tricks and proper rehualing like we did with vram)"

It carries step 6 of the plan `rust-rewrite-for-0-10`, free roam's frame rate and 1 percent lows. The ranking, the numbers and the rules every fix follows are in `docs/research/ranked-methods-for-free-roam.md`. Nothing here is built until the owner says so.

## Order

The first three are lossless and took the owner's own frame from 18.6 to 13.8 ms in the replay. Each later step is tried in the replay first and dropped if it does not pay.

Since 2026-12-24 each step is also held against the owner's drive played back in the game, `docs/research/one-drive-with-and-without-the-mod-2026-12-24.md`. With what was built by then the drive runs at 69 to 71 frames a second, its 1 percent low at 42 to 48, and 22 of its 154 places reach 80. The forests, the highway through them and the country road are the slowest, at 65 to 67, and the built up part the fastest, at 81.

On 2026-12-25 the short replay by the Ringwerk, `logs/solid-2-without-20261225`, ran at 76 frames a second, with every fix of `0.5`. 66 of 100 frames took longer than one at 80, and the card was the limit in 80 of 100. Its forest from second 140 on ran at 69 and the quickest stretches at 83. By step of the card, in ms a frame, with `acevo-tools steps`.

| Step | Forest, 2:20 to 2:44 | Quick, 1:20 to 1:39 |
|---|---|---|
| Main pass | 4.67 | 3.57 |
| Depth pass, moving and still | 2.55 | 1.57 |
| After the picture, DLSS among it | 2.29 | 2.20 |
| Fog and clouds | 0.94 | 0.93 |

So the two passes that draw things make 2.1 ms of the difference, and they are nearly half of the forest's frame. The forest needs about 2.3 ms less to hold 80, and more for room.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | our own culling shader in place of the game's, so hidden cars, houses and trees are not drawn, with a count of wrong culls in the development build | | owner | done |
| 2 | the terrain's real heights written into its tiles, so the game stops drawing ground nobody sees | | owner | done |
| 3 | shared corners in the depth pass through index buffers of our own | | owner | pending |
| 4 | a new capture on an open road and one on a full grid, then the list ranked again from them | | owner | pending |
| 5 | a second check for hidden things against this frame's own depth, so nothing pops in and the safety margin can shrink | | owner | skipped |
| 6 | the plants shaded once per visible pixel, or their hidden triangles skipped, whichever the replay shows is faster | | owner | pending |
| 7 | fog, clouds and probe filtering beside the depth pass | | owner | pending |
| 8 | the smaller leads on probes, shadows, smoke, texture feedback and the driver's shader optimisations | | owner | pending |
| 9 | no long frames on the way, the ones that come at the same places on the road first, BUG-034 | | agent | pending |
| 10 | Only triangles that can show go through the main pass, BUILD-043, in place of step 5, which would win next to nothing | | agent | done |
| 11 | The same for the depth pass, once BUILD-043 has paid in the game | | agent | done |
| 12 | More of the game's own threads draw, TODO-033, since its main thread caps a drive at some 70 fps | | agent | done |
| 13 | The physics waits asleep instead of in a loop, TODO-034, for the heat | | agent | done |
| 14 | The check of hidden triangles made cheaper for the processor, BUG-038 | | agent | pending |
| 15 | The small wins together, the mirrors' ground, lighter trees in the shadows, the owner's car, only if they add up | | agent | pending |
| 16 | What the game's thread waits for before the passes, 2.5 to 3 ms a frame, TODO-035 | | agent | done |
| 17 | The sun's shadows of things that stand still are kept | | agent | pending |

## Done when

Free roam holds a stable 80 fps on the reference machine over the owner's usual drive at the owner's settings, and an average of 80 is not enough. The 1 percent low is at 80 fps too, the villages, the forests and the other heavy spots included, with no popping the owner can see and the picture unchanged. On 2026-12-22 the average was 71 fps and the 1 percent low 38.4, so the stutters count as much as the median from here on.
