---
name: BUILD-046-the-ground-is-drawn-coarser-where-its-picture-is-small
kind: build-spec
description: mirrors, shadows, reflections and the texture step get the whole ground at full detail, 1.3 to 1.5 million triangles for a few thousand pixels in the mirrors alone, so the mod gives these passes a coarser grid of the same tiles
updated: 2026-12-26
links: [plans/free-roam-at-80-fps.md, docs/systems/the-free-roam-ground.md, docs/research/what-is-left-after-the-hidden-triangles.md]
author: ecstra
editor: ecstra
status: dropped
branch: feat/small-pictures-get-less-detail
born: 2026-12-26
done: 2026-12-26
---

## Goal

The mirrors are 768 by 192 pixels, a sun's shadow is 1,024 by 1,024, a face of the reflections 128 by 128. The game draws each of them with the ground at the detail of the full screen, 8,192 triangles a tile. In the frame with traffic the mirrors get 1,548,288 ground triangles and 3,297 pixels show any. After this these pictures get a ground as fine as they can show, and the frame gets about half a millisecond back on every road, with nothing drawn late and nothing left out.

## Behaviour

- In the mirrors and in the sun's shadows a ground tile is drawn with every second corner, 2,176 triangles in place of 8,192.
- In the reflections and in the step that finds out which textures are needed it is drawn with every eighth, 352 triangles. Nobody looks at either picture directly.
- The outer edge of each tile keeps every corner it has. So no gap opens to the tile beside it, whatever its level.
- The main picture and its depth passes keep the ground as it is.
- Everything else of the draw stays the game's, its tiles, its heights, its material and its light.
- The log says once that it is in place, or why not, and the summary how many draws it took.

## Edge cases

- A draw that is not the ground's tile, known by the size of its corners and its indices and by its corners' stride. It stays the game's.
- A race track. It has no such ground, and nothing happens.
- A pass of another kind, a headset's among them. The kinds are named, and any other stays the game's.
- The memory for the lists cannot be made. The game draws all of it as before, with one line.
- A graphics change that builds the renderer anew. The lists are made again on the new device if it is another one.
- MSAA, any resolution, any card, 6 to 24 GB. The change is in the triangles alone and takes 64 KB. The mirrors are larger at higher settings, and every second corner is still at least as fine as half a metre to a metre near the car.
- A game build whose bytes differ. The hooks stand down as they do for the check of single triangles.

## Out of scope

- Trees in the shadows, 0.74 ms in the 50 fps forest, whose lighter form needs leaves of its own.
- Hiding ground tiles in the mirrors behind others.

## Decisions

- **Is this the best method?** The owner agreed at 12:20 to spread fog, shadows, mirrors and reflections over two frames. Reading them showed two reasons against it. A shadow one frame old jumps by up to 40 cm under a car at speed in every second frame, and the mirrors have such a switch in the game's own settings. And it showed why these steps cost so much. In the lab, with a quarter of the triangles in just these four, they fall from 2.87 to 1.39 ms. The ground is a third to a half of that and the simplest, since one grid makes all of its tiles.
- Leaving the ground out of these pictures was weighed. It throws shadows on itself in the hills and is seen in the mirrors.
- A coarser level of the game's own was weighed. Its tiles are picked for all passes at once, `0xC9E900`.
- Every fourth corner for all four was tried and saves 0.05 ms more. Near the car it stands more than 10 cm above the real ground in 1 of 100 places and 25 in 1 of 1,000, which may throw a false shadow into a ditch. With every second one it is 4 and 9 cm, `logs/lab/groundsteps.py` over the heights of three squares.
- Keeping the draw's own count and filling the list up with empty triangles was tried. It wins only 0.30 of 0.49 ms, since the card still goes through the empty ones. So the count is written into the game's command on the card, which the game writes anew each frame.
- **The weakest point** is a false shadow or a line of light on uneven ground in the sun. The lab's forest frames cannot show it, since they lack the ground's finest heights. The village shows none. The owner's replay with pictures has to settle it.

## Proof

- Tests of the lists, that they cover a tile once and only once, have every corner of its edge and turn the way the game's do.
- A test on the software card that the draw taken over draws the coarse list for the same tiles and leaves the game's indices in place behind it.
- The lab on four frames, the time of the four passes and the pictures against two equal runs.
- The owner's replay with and without, pictures and time.
- `brain gates` green.

## Changes

- 2026-12-26, 12:52. **The reflections keep the draw's own count.** They draw the ground three times with few tiles, and the card's wait before each count is written cost 0.03 ms where the shorter list won 0.01. Their list is filled up to the game's length.
- The test on the software card holds what is told to the list and what lies in the card's buffer. The draw itself needs a whole pipeline of the game's and is proven in the lab.
- 2026-12-26, 12:51. In the lab the four passes fall from 2.87 to 2.51 ms in the forest and from 2.73 to 2.38 in traffic. In the village they fell from 4.85 to 3.85 and in the rain from 4.05 to 3.13, both with more ground in them than the game draws with today's mod. The final picture changes no more than two equal runs differ in either, and the mirrors in a few far slopes no eye could tell.
- 2026-12-26, 13:40. **In the game it wins nothing that shows, and it does throw false shadows.** The owner's drive and replay of 13:05 to 13:30, `logs/small-1-20261226`. In the replay the frame is 0.01 ms longer with it, give or take 0.08, over 75 turns, and shorter in 39 of them. In the drive the middle of 49 turns is 0.04 ms shorter. In 7 of 153 moments a bank or a ditch beside the road got a shadow it does not have, or lost one, 500 to 1,600 pixels by 18 to 25 of 255, at seconds 46, 76, 82, 84, 90, 92 and 94. The pictures show it in both of the two with the fix and in neither without. That is the weakest point named above, so the advice is to drop it.
- 2026-12-26, 13:53. **The owner dropped it**, "Drop it". The card's own work did fall by 0.17 ms a frame in the replay, from 13.10 to 12.93, and its wait for the processor rose by 0.12, `logs/tools/whole.py`, BUG-038. So a shadow with every corner and the mirrors and the reflections alone with fewer might pay a little once the processor is no longer in the way. The code was never merged. Its head was c8cbcbd, and its three commits lie as patches in `logs/dropped/coarse-ground`.
- 2026-12-26, 13:55. The owner asked "are you sure we havent dug deep enough to fix that properly? is it work keeping or debug and fixing?", and the steps taken apart, `logs/tools/partturns.py`, say **the advice to drop all of it was too quick**. In the drive the mirrors fell by 0.19 ms of 0.79 in 27 of 27 turns, the sun's shadows by 0.08 of 0.26 in 24, the step for textures by 0.03 of 0.19 in 24. The false shadows can come from the shadows alone. So the mirrors and the step for textures are worth keeping, 0.21 ms, and the shadows go back to the game's ground. The frame gets shorter by it only once the processor is out of the way, BUG-038.
- 2026-12-26, 14:02. The owner's bar for small wins. "if we have 10 things that give 1fps each (or multiple things combined giving huge FPS boost) then sure. Otherwise if it provides minute diff (such as 0.2 fps) then not worth it." So it stays dropped, and the part for the mirrors is taken up again only as one of several small wins that go in together.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec | | agent | done |
| 2 | The lists and their tests | | agent | done |
| 3 | The hook | | agent | done |
| 4 | The lab, time and pictures | | agent | done |
| 5 | The owner's replay, with and without | | agent | done |
| 6 | The docs, and the gates green | | agent | skipped |

