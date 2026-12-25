---
name: free-roam-at-80-fps
kind: plan
description: take free roam from a median of 18.4 ms to 80 fps on the reference machine with the picture unchanged, one measured fix at a time
updated: 2026-12-25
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

It carries step 6 of the plan `rust-rewrite-for-0-10`, free roam's frame rate and 1 percent lows. The ranking, the numbers and the rules every fix follows are in `docs/research/ranked-methods-for-free-roam.md`. Nothing here is built until the owner says so.

## Order

The first three are lossless and took the owner's own frame from 18.6 to 13.8 ms in the replay. Each later step is tried in the replay first and dropped if it does not pay.

Since 2026-12-24 each step is also held against the owner's drive played back in the game, `docs/research/one-drive-with-and-without-the-mod-2026-12-24.md`. With what was built by then the drive runs at 69 to 71 frames a second, its 1 percent low at 42 to 48, and 22 of its 154 places reach 80. The forests, the highway through them and the country road are the slowest, at 65 to 67, and the built up part the fastest, at 81.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | our own culling shader in place of the game's, so hidden cars, houses and trees are not drawn, with a count of wrong culls in the development build | | owner | pending |
| 2 | the terrain's real heights written into its tiles, so the game stops drawing ground nobody sees | | owner | pending |
| 3 | shared corners in the depth pass through index buffers of our own | | owner | pending |
| 4 | a new capture on an open road and one on a full grid, then the list ranked again from them | | owner | pending |
| 5 | a second check for hidden things against this frame's own depth, so nothing pops in and the safety margin can shrink | | owner | pending |
| 6 | the plants shaded once per visible pixel, or their hidden triangles skipped, whichever the replay shows is faster | | owner | pending |
| 7 | fog, clouds and probe filtering beside the depth pass | | owner | pending |
| 8 | the smaller leads on probes, shadows, smoke, texture feedback and the driver's shader optimisations | | owner | pending |
| 9 | no long frames on the way, the ones that come at the same places on the road first, BUG-034 | | agent | pending |

## Done when

Free roam holds a stable 80 fps on the reference machine over the owner's usual drive at the owner's settings, and an average of 80 is not enough. The 1 percent low is at 80 fps too, the villages, the forests and the other heavy spots included, with no popping the owner can see and the picture unchanged. On 2026-12-22 the average was 71 fps and the 1 percent low 38.4, so the stutters count as much as the median from here on.
