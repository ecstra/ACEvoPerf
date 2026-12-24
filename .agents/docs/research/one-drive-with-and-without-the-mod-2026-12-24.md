---
name: one-drive-with-and-without-the-mod-2026-12-24
kind: doc
description: the same five minute drive played as a replay with every fix left out and with every fix on, 54 against 71 frames a second, 153 of 153 places faster, and the textures that go missing without them
updated: 2026-12-24
links: [docs/ops/measuring.md, bugs/BUG-004-the-terrain-shows-through-the-road-in-free-roam.md, plans/free-roam-at-80-fps.md]
author: ecstra
editor: ecstra
---

The first real comparison of BUILD-024. The owner's drive of 2026-12-24 over 307 s, free roam at the Eifel with traffic off, was played four times on 0.10.2 at 1920 by 1080 on the reference machine with one test build, twice with every fix left out and twice with every fix on. The sessions are `logs/pass-2-no-fixes-20261224/` and `logs/pass-3-every-fix-20261224/`, which git ignores. The two passes of the second are the baseline for every change that comes.

## Speed

| | Without | Without again | With | With again |
|---|---|---|---|---|
| Frames a second | 54.2 | 54.5 | 70.8 | 69.0 |
| 1 percent low | 32.0 | 28.0 | 47.6 | 42.2 |
| Frames slower than one at 80, of 100 | 98 | 98 | 80 | 85 |
| Longest frame, ms | 124 | 179 | 75 | 149 |
| Texture memory, MB | 1,024 | 1,024 | 1,262 | 1,262 |
| Card clock, MHz | 1,665 | 1,650 | 1,650 | 1,627 |
| Card heat at most, C | 87 | 87 | 87 | 87 |

- All 153 places of two seconds got faster, by far more than the 1.1 ms two passes without the fixes differ by. The most won 9 ms a frame.
- Two passes of one version differ by about 1 ms a frame at 19 of 20 places. A change smaller than that does not show in one pass.
- The game picks the size of the texture memory, and the larger one is a fix of the mod's own, so the passes were not held at equal sizes on purpose.

## Where the 80 is missing

From the two passes with every fix. 22 of the 154 places reach 80 frames a second, and 16 stay below 60.

| Part of the drive | Frames a second | 1 percent low |
|---|---|---|
| Built up, 1:40 to 2:22 | 80.9 | 58.3 |
| Villages, up to 1:00 | 73.9 | 51.2 |
| Highway through forest, 2:22 to 4:00 | 67.2 | 44.9 |
| Country road, 4:00 to 5:06 | 66.1 | 41.2 |
| Forest road, 1:00 to 1:40 | 65.5 | 44.6 |

- The slowest places are 1:08 to 1:14 in the forest, 52 to 54, 4:36 to 4:44 beside the maize field, 54 to 56, and 3:50 to 3:58, 55 to 57. So trees and plants cost the most, and houses the least.
- Single long frames came at 0:58, 4:04 and 4:38, of 124 to 149 ms. Each came in one of the two passes alone, so they do not hang on the place.

## Pictures

- All 306 pictures of a version stand at the same moment and the same place as the other's, so none was left out.
- Without the fixes textures are missing all along the drive. Lane markings are gone, the pavement is pale blue or black, the tunnel at 2:28 has black walls, the grass of the roundabout at 2:18 is bright green in one of two passes, and concrete is smooth. 13,190 loads gave up on the full texture memory in the three passes of that launch, 1,368 of them a texture's first.
- With every fix no load gave up. All 153 pictures of the first pass were looked at, small, and nothing was missing or in a wrong colour in them.
- **The passes without the fixes are not the game without the mod.** The guard against the hang stays in and is what gives the loads up, BUG-004. How much of this the untouched game shows is not known.
- Two passes of one version differ in up to 27 of 100 squares at 19 of 20 moments without the fixes, since which textures are missing changes. With them the worst are the ones where leaves hang right in front of the camera, 1:46 to 1:54, up to 45. A change in such a picture says nothing.
- The replay's bar showed in some pictures of the first pass without the fixes, since the mouse was moved.
