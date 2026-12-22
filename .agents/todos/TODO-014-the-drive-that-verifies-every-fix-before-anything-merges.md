---
name: TODO-014-the-drive-that-verifies-every-fix-before-anything-merges
kind: todo
description: one session with the new version and one with the old at the same spots, so each of the fixes is proven or sent back before the branches merge
updated: 2026-12-22
links: [build-specs/BUILD-014-keep-the-texture-pool-through-a-graphics-change.md, build-specs/BUILD-015-give-back-the-video-memory-directstorage-keeps-for-decompression.md, build-specs/BUILD-016-our-own-culling-shader-stops-drawing-hidden-objects.md, build-specs/BUILD-017-hidden-ground-is-no-longer-drawn.md, build-specs/BUILD-018-keep-the-texture-pool-without-freeing-the-old-renderer-early.md]
author: ecstra
editor: ecstra
status: done
by: owner
area: tooling
born: 2026-12-22
done: 2026-12-22
---

## What

The owner asked on 2026-12-22, "should we not verify our current fixes? Are we proceeding properly?" Nothing new is built until this is done, apart from the cockpit fix below.

| Fix | Proven so far | Still to see |
|---|---|---|
| Texture pool after a graphics change | No hang in three switches, the pool kept through 13 changes | Textures as sharp as before a change, by eye, right after a load |
| 260 MB given back | The memory is free, no fault seen | Loads no slower, 26.3, 33.0 and 23.7 s against 24.5 with the old version |
| Hidden objects | At most 7 texels lost in six captures at speed | No popping by eye, the distant grass above all, and no loss of speed in the cockpit |
| Hidden ground | No hole seen in one drive | Hills and fast looks around, since the bench cannot test it |
| All together | 53 to 71 fps in one free roam drive | The same on the Nürburgring, in the cockpit and in a replay |

1. The cockpit first, where our shader seemed to cost 3 ms more than the game's. Done on 2026-12-22, more than half a millisecond faster than the game's now at any speed, and 0.4 ms slower for the one frame after a hitch.
2. Then one launch with the new version, one without the hidden objects fix for the grass, and one with the old version, at the same spots, with the numbered steps in chat.
3. Each fix then merges on the owner's word or goes back.

## Launch 1, the new version

2026-12-22, 19:55 to 20:12, the development build of e94d849 with all four fixes, session `verify-1-new-20261222`. Free roam by night for a minute and by day for six, then two laps and a replay at the Red Bull Ring, which the owner took in place of the Nürburgring. The card stood at 86 to 87 C all the way, at 1,658 MHz against 1,742 in the drive with the old version that afternoon.

| Stretch | Average | 1 percent low |
|---|---|---|
| Free roam, chase view | 63.3 fps | 44.3 fps |
| Free roam, cockpit | 56 to 58 fps | 40 to 47 fps |
| Free roam, the whole second half | 63.8 fps | 36.3 fps |
| Red Bull Ring, race | 92.8 fps | 69.1 fps |
| Replay with the crowd in view | 33.6 fps | 17.5 fps |

- No crash, and the graphics change right after the Red Bull Ring had loaded kept the whole texture pool.
- Free roam loaded in 25.5 and 26.8 s, against 24.5 with the old version.
- The average is lower than the 71 of the afternoon since the card ran hotter. Every step of the frame is slower by about the same share, the ones that never change among them, 10 percent for the ambient occlusion and 16 for the work after the picture. The fair comparison is the old version on a card just as hot.
- "Everything is blur just 30 seconds in the second run", and "I moved to another \"section\" of the world and car immediately full res". BUG-002 has what the texture pool did.
- "holy smokes the replay was lagging as soon as people were in the view at the beginning". Filed as a bug of its own.
- Leaving free roam the frames stood still for 15 s, until the mod's own fix for the hang cancelled 191 loads and the game went on. That is the first time it was seen acting in the game.
- The owner cannot look around in the cockpit, since the game does not bind his right stick, and he got stuck there after a minute.

- After the drive he added that grass popped in, above all around his car, with a few small holes he could not place. BUILD-016 has the cause of the first and its fix.

## Launch 3, the old version

2026-12-22, 20:31 to 20:41, the development build of `0.5` at 3c86117, session `verify-3-old-20261222`. It never got to drive.

- The owner set DLSS back to Ultra Quality at the menu. The game cut the texture pool from 1,129 to 630 MB, as it does without our pool fix.
- Free roam then loaded until 20:33:13 and jammed. The pool stood at 10,080 of 10,080 tiles for more than eight minutes, with loads waiting on it about 900,000 times a second, and the loading screen went on drawing until he ended the game.
- The same change in launch 1 kept the whole pool. So the pool fix cures this way into the jam, and BUG-011 is this jam.
- A full snapshot of the game's memory in that state lies in the session's folder as `jam.dmp`, 15 GB, for the memory step.

## Launch 4, the new version with the grass fix

2026-12-22, 21:10 to 21:16, the development build of c7f642f, session `verify-4-grass-20261222`. Free roam by day for four minutes, new roads and a highway among them, with the graphics settings left alone.

- 65.8 fps on average, a 1 percent low of 42.2 and a median frame of 15.0 ms. Four frames of 16,459 took longer than 33 ms, the longest 91. Free roam loaded in 25.6 s, and 6,107 ground tiles were measured.
- "FPS was wonky all over the place." It went from 73 fps to 52 and back to 74 within two minutes. The slow stretch, 21:13:38 to 21:13:56, spent 9.7 ms on the depth and the main pass where the fast one spent 5.4, so it is what there is to draw. On top the card fell from 1,850 to 1,620 MHz as it reached 87 C. The processor never held it up.
- "A gradual radius based popin. Like grass in the distant is clearerer only near the car and it redraws or something." That is the game's own detail levels, BUG-008 has them. No holes were seen.
- The texture pool ran full for some seconds several times from 21:14:28 on and cleared by itself each time.

## Why

Six branches stand on each other and none is merged. A fault found late in the lowest one has to be put right through all of them.

## Done when

Every line of the table is proven or filed as a bug, and the owner has said which branches merge.
