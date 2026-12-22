---
name: the-four-fixes-in-the-game-2026-12-22
kind: doc
description: the first drives with the pool, decompression, culling and ground changes against the old version the same day, free roam from 53 to 71 fps, and a crash of the pool fix's own that was since fixed
updated: 2026-12-22
links: [build-specs/BUILD-016-our-own-culling-shader-stops-drawing-hidden-objects.md, build-specs/BUILD-017-hidden-ground-is-no-longer-drawn.md, bugs/BUG-006-the-graphics-card-hangs-when-the-game-leaves-fullscreen-at-a-lower-resolution.md]
author: ecstra
editor: ecstra
---

# The four fixes in the game, 2026-12-22

Two launches by the owner on 0.10.2, the same settings, an hour apart at most. The new version is the development build of e800de7, session `four-fixes-1-20261222`. The old one is a development build of `0.5` at 3c86117, session `old-version-1-20261222`. The owner drove the same roads as near as could be.

## Speed

| Free roam | Old version | New version |
|---|---|---|
| Average while driving | 53.1 fps | 71.0 fps |
| 1 percent low | 27.3 fps | 38.4 fps |
| Median frame | 18.6 ms | 14.0 ms |
| Parked where it starts, average | 58.8 fps | 66.5 fps |

- The old version matches the drive of 2026-12-17, 53.0 fps and 18.4 ms.
- Milliseconds a frame while driving. The main pass went from 6.08 to 3.78, the depth pass from 3.63 to 1.86, the reflection probe from 0.74 to 0.21 and the sun's shadows from 1.00 to 0.75.
- Both runs reached 86 to 87 C and the card slowed for most of the drive.
- The median is still 1.5 ms above the 12.5 ms of 80 fps.

## What held

- All four fixes went in, with no line of the log refusing a place. The ground measured 3,168 tiles.
- The texture pool started at 1,262 MB against 1,024 and went to 1,230, 1,324 and 1,268 MB over three graphics changes. The old version fell to 574 and then 512 MB.
- The owner found a graphics change near instant, where it took seconds before.
- No hole in the ground was seen.

## What did not

- The new version crashed seconds after a change to 1280x720, as the game put the monitor's resolution back, and again when the owner repeated it. The pool fix caused it by freeing the old renderer early, and BUILD-018 rebuilt it without that. BUG-006 has the whole hunt.
- The free roam world loaded in 26.3 and 33.0 s with the new version and in 24.5 s with the old one. Three loads are too few to call it slower, and the decompression change is the one to watch.
- Two things the owner saw with the new version are not settled. "Some mirrors were popping in on buildings", which he could not tell apart from the shadows. And "certain distant grass and shading is loading in", where of the old version he said "The popin of shading and clarity still happens, not grass". Neither is explained yet. The bench of BUILD-019 shows no grass lost to the hidden objects fix in the six captures at speed that play whole, as BUILD-016 says under Changes, so it takes a look in the game with that fix on and off at one spot.
- The Nürburgring and a replay were not driven.
- The dark smudges, the late sharpening and the blur after three to four minutes are in both versions, BUG-007 and BUG-008.
