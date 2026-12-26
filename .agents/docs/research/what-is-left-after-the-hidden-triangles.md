---
name: what-is-left-after-the-hidden-triangles
kind: doc
description: the search for the next big step on 2026-12-26, what four promising ways won when they were measured, why lighter models, a second queue and cheaper lighting are not it, and what is left
updated: 2026-12-26
links: [docs/research/where-the-corners-go.md, docs/research/ranked-methods-for-free-roam.md, plans/free-roam-at-80-fps.md]
author: ecstra
editor: ecstra
---

The owner asked for a bigger step on 2026-12-26 at 11:52, in the spirit of Sodium and Distant Horizons for Minecraft. Everything here was measured with the two looks of BUILD-045 on, in the lab at 1,387 MHz with the 50 fps forest and the frame in traffic, or read from his sessions `looks-1-20261226`, a live drive with traffic, and `memory-1-20261226`, the long replay.

## What holds the frame back

- **In the live drive it is the card in every frame**, 15.28 ms on average, 17.2 for the slowest tenth and 19.3 for the slowest hundredth, and it never stands idle. 80 fps is 12.5 ms and 70 is 14.3.
- In the replay, with no traffic and no mirrors, the card takes 12.85 ms and stands idle for over half a millisecond in 34 of 100 frames, since the game's main thread is busy for 85 of 100 of the time. So the processor is the next limit right behind the card.
- The card does some 30 steps strictly one after another. With the looks on, the largest are the main pass at 3.9 ms in the replay's slow quarter, the finishing step with DLSS at 2.3, the depth passes at 2.0, fog at 1.0 and the looks at 0.9.

## Tried and dropped

| Way | What was expected | What it won |
|---|---|---|
| Lighter models, a half, a quarter or an eighth of the triangles of everything past 20 m | 3 to 4 ms | Main pass nothing in the forest and 0.2 ms in traffic, depth passes 0.1 to 0.3 less, mirrors nothing. The check itself 0.05 to 0.2 less |
| Fog on the card's second queue, beside the shadows and the depth | 0.7 to 1 ms | 0.6 to 1.0 ms slower, 15.5 to 15.9 against 14.9. Splitting the frame alone costs 0.25, and running side by side won nothing back |
| The ground through the looks | 0.3 ms | At most 0.1, its corners are cheap |
| Any one feature of the lighting | One dear one | All of it together is 0.95 of the main pass's 4.4. Light from the surroundings 0.50, lamps 0.39, fog 0.22, decals 0.16 |
| Blurrier textures in the main pass | Less waiting for memory | 0.1 ms |
| Draw commands with nothing in them left out, 4,670 of 5,205 a frame in the forest and 2,990 of 4,200 in traffic | 1 to 2 ms | Nothing, the main pass 4.443 and 4.446 ms, the depth passes at most 0.05 less, `logs/lab/skipcmp.sh` |
| Near leaves before far ones in the depth and shadow steps, whose test runs on 6.8 to 6.9 million pixels where the picture has 1.2 | Up to 0.4 ms | At most 0.07, measured with the whole depth already there, `logs/lab/again.sh`. The card tests hidden leaves all the same |
| A lean program for that test, 96 lines for the game's 24 KB, which serves several samples a pixel, `logs/lab/lean/depth.hlsl` | 0.3 to 0.6 ms | 0.77 and 0.78 ms in the forest, 0.80 and 0.75 in traffic. Of the 0.77, 0.38 is the reading of the leaf's picture whatever its detail or filter, `logs/lab/leanms.sh` |
| Fewer commands from the mod's own check, 5,205 and 5,001 in the two looks of the forest | Some tenths | Nothing, a thousand of them cost 0.005 ms, `logs/lab/cmdcost.py` |
| One matrix for each piece in the check's second look, where each corner goes through two | 0.1 to 0.2 ms | Nothing, 1.02 ms with either, `logs/lab/ownms.sh`. The look waits for the corners to be read |
| The sun's shadows of what stands still kept for three to six frames, BUILD-051 | 0.4 to 0.6 ms | 0.29 ms in a drive, 70.8 to 72.3 fps, dropped on the owner's word, who wanted a large gain or none |

- **Why lighter models win so little.** The triangles that show are 14 pixels large on average in the forest, and only 82,000 of 529,000 of the trees' are under one pixel, `logs/lab/sizes.py`. The tiny ones were mostly hidden, and those are gone already. Others measured large wins at one pixel a triangle, 10.3 to 4.1 ms on an RTX 3070, http://filmicworlds.com/blog/visibility-buffer-rendering-with-material-graphs/, and this game is no longer there. The test leaves leaves out without enlarging the rest, so more shows behind them, and a real one would win a little more.
- The second queue was tried on the owner's RTX 3060 alone, and with fog, light probes and lamps. A card of AMD's may do better. DLSS is not in the lab.
- 2.0 of the main pass's 2.9 ms of pixels stay with all lighting off. That is the game's material program itself, some 99 KB of it, shaded for tiny triangles too.

## What Sodium and Distant Horizons do

- Sodium keeps what it worked out for a part of the world and only does it again when that part changes. Its change list names a cache for each region of the terrain, https://modrinth.com/mod/sodium/changelog.
- Distant Horizons draws far land from simple copies it built once, and fades them into the near one, https://www.curseforge.com/minecraft/mc-mods/distant-horizons. This game has flat pictures for far trees and painted houses already, so that part is taken.
- What both share is work that is done once and used again. This game does so for its clouds and its fog alone.

## The small pictures get the detail of the large one

Found on 2026-12-26, 12:22 to 12:50, while looking at how fog, shadows, mirrors and reflections could take turns.

- The sun's shadow is a picture of 1,024 by 1,024, the mirrors one of 768 by 192, a face of the reflections one of 128 by 128. The game draws each with the models at the detail the full screen gets, 3.2 million triangles for the shadows of the 50 fps forest and 1.3 to 1.5 million of the ground alone for the mirrors, of which 3,300 to 13,600 pixels show any.
- **Here the number of triangles does matter**, unlike in the main pass. The four together, at 1,387 MHz.

| Frame | As the game has it | A half of the triangles | A quarter | One a thing |
|---|---|---|---|---|
| Forest of 50 fps | 2.87 ms | 1.84 | 1.39 | 1.06 |
| Traffic at 215 km/h | 2.72 ms | | 1.52 | |

- **The ground is the simplest part of it**, one grid of 64 by 64 cells for all tiles, and takes 0.74 ms of the forest's 2.87. BUILD-046 drew it with every second corner in the mirrors and the shadows and with every eighth in the two others. In the lab that won 0.36 and 0.35 ms in the two frames, and 1.0 and 0.9 in the village and the rain, which are captures without the mod's real heights and so have more of the ground in them. **In the game the frame got no shorter.** The card worked 0.17 ms less and waited 0.12 longer for the processor, and some banks got false shadows, so it was dropped.
- **The trees in the shadows** are the next, 0.74 ms in the forest. They need a lighter form with larger leaves, or their shadows get thin.
- Each time the card writes into a command it is about to draw from, it waits for what it is drawing. Three such places in the reflections cost more than they won.
- **Trap: the lab's forest and traffic have no near ground.** The mod brings in the finest heights by its own blocks, which a capture does not hold, so the ground near the camera falls away in both and is missing in their mirrors. Their times hold for the number of triangles alone, and the 0.93 ms of the ground in the forest's main pass, `docs/research/where-the-corners-go.md`, is for cliffs that are not there in the game. The village and the rain show it right.
- **Trap: the rain's picture shifts by 1.2 percent in brightness in every other run** with nothing changed, so it takes several runs to call anything a change there.

## Why the steps do not take turns

Spreading them over two frames was the owner's go at 12:20 and was dropped for the way above.

- A shadow one frame old stands up to 40 cm off under a car at 30 m a second, in every other frame.
- The fog already mixes each frame with the ones before, `temporalReproject` and `historyIndex` in its program, and the clouds take 16 frames. Its grid turns with the camera, so an old one is off by a cell in a bend.
- The mirrors have such a switch of the game's own, `alternate_rendering`, and work out the frame between by themselves.

## Work that is done once, and leaves shaded once

Two leads tried in the lab on 2026-12-26, 18:26 to 18:35, on the owner's word of 18:26, "Start both tests". Times are at 1,387 MHz, and a drive runs at some 1,700.

**The sun's shadows of things that stand still can be kept.** This is the Sodium idea, and the capture shows what it needs.

- The game draws three pictures of 1,024 by 1,024 places for the sun and one for the player's car. In the forest they take 0.37, 0.66, 0.25 and 0.08 ms, in traffic 0.30, 0.48, 0.22 and 0.06.
- **They always cover the same.** The three are 152.12, 397.75 and 1,458.00 m wide in both frames, a place is 0.149, 0.388 and 1.424 m, and each is as deep as it is wide. So a picture of the frame before is off by the way the camera went and nothing else, half a metre at 30 m a second. The pass's constants hold it, the sun's view at five rows and its width at thirteen rows of four numbers.
- **Nearly all in them stands still.** What moves is 66,000 of 3.1 million triangles in the forest and 81,000 of 2.8 million in traffic, and the game draws it in another way than the rest.
- Kept with the matrix it was drawn with, an old picture is right for all that stands still. Tried in the lab from 18:42 to 18:55, kept pictures came back bit for bit and cost 0.15 ms for all three. A picture that lasts has to be drawn with all things in its box, which costs 1.86 and 1.51 ms and not 1.28 and 1.00, so the near one is drawn anew every third frame and the others every sixth.
- By these times that saves 0.74 ms in the forest and 0.52 in traffic, 0.4 to 0.6 of a drive's frame by estimate. Built as BUILD-051 and driven once, it won 0.29 ms and was dropped. How all of it works stands in the page on how the sun's shadows are drawn under the systems.

**Leaves cost twice what a road does, and coarser shading does not help.** `logs/lab/leafms.sh`.

| | Forest | Traffic |
|---|---|---|
| Main pass | 4.44 ms | 3.74 |
| Plants in it | 2.64 | 2.11 |
| Plants with pixels that do nothing | 0.60 | 0.46 |
| Plants shaded for 2 by 2 pixels at once | 2.44 | 1.93 |

- So 2.0 and 1.65 ms are the plants' pixels alone. A leaf's pixel takes 2.9 ns and a road's 1.3 to 1.5.
- Shading for 2 by 2 pixels takes the shaded pixels from 454,579 to 288,629 for the largest group and the time by 8 percent. The card always shades four at once, and a leaf fills few of them.
- Shading each visible pixel once would win some 1.3 ms here and 1 ms in a drive, by estimate. It needs the game's own program for surfaces, 5,611 lines and 75 readings of textures for the leaves, turned into another form on the player's machine, since nothing of the game's can ship. That is a large work with much that can go wrong.

## What is left

- **The processor first**, BUG-038. In the drive of 2026-12-26 at 13:07 the card waited 2.2 ms a frame for it, twice as long as the day before, so work taken off the card alone no longer makes the frame shorter there. The line above that the card is the limit in every live frame came from PresentMon, whose idle time cannot be trusted alone.
- **The small pictures**, as above, the trees in the sun's shadows. In the live drive the shadows take some 1.0 ms, the mirrors 0.78 and the light probe 0.23, each in nearly every frame, `logs/tools/everyframe.py`, and the feedback for textures 0.30 in 45 of 100.
- **Heat.** TODO-031. The card loses 6 percent of its clock to it for more than half of a drive, up to 0.9 ms. The game's threads take four cores. Whoever waits for a group of jobs, `0x2A96200`, asks again and again without a rest until they are done, the main thread among them. An idle worker sleeps, `0x2A95E00`, so that part is sound. How much of the four cores is waiting has to be sampled in a running game.
- **The owner's car**, TODO-030, about 0.4 ms by estimate, and a small copy of the corners for the check, 0.25 ms in the forest.
