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

- **Why lighter models win so little.** The triangles that show are 14 pixels large on average in the forest, and only 82,000 of 529,000 of the trees' are under one pixel, `logs/lab/sizes.py`. The tiny ones were mostly hidden, and those are gone already. Others measured large wins at one pixel a triangle, 10.3 to 4.1 ms on an RTX 3070, http://filmicworlds.com/blog/visibility-buffer-rendering-with-material-graphs/, and this game is no longer there. The test leaves leaves out without enlarging the rest, so more shows behind them, and a real one would win a little more.
- The second queue was tried on the owner's RTX 3060 alone, and with fog, light probes and lamps. A card of AMD's may do better. DLSS is not in the lab.
- 2.0 of the main pass's 2.9 ms of pixels stay with all lighting off. That is the game's material program itself, some 99 KB of it, shaded for tiny triangles too.

## What Sodium and Distant Horizons do

- Sodium keeps what it worked out for a part of the world and only does it again when that part changes. Its change list names a cache for each region of the terrain, https://modrinth.com/mod/sodium/changelog.
- Distant Horizons draws far land from simple copies it built once, and fades them into the near one, https://www.curseforge.com/minecraft/mc-mods/distant-horizons. This game has flat pictures for far trees and painted houses already, so that part is taken.
- What both share is work that is done once and used again. That is what this game does not do for fog, shadows and light.

## What is left

- **Steps that need not run in every frame.** Fog takes 0.94 ms, the sun's shadows some 1.0, the mirrors 0.78 and the light probe 0.23, each in nearly every frame of the live drive, `logs/tools/everyframe.py`. The game's own feedback for textures runs in only 45 of 100. Spread evenly, a half of those 3 ms is up to 1.5 ms off every frame. The risk is a shadow or a fog that is one frame old, which has to be seen in pictures at speed before it is built.
- **Heat.** TODO-031. The card loses 6 percent of its clock to it for more than half of a drive, up to 0.9 ms. The game's threads take four cores. Whoever waits for a group of jobs, `0x2A96200`, asks again and again without a rest until they are done, the main thread among them. An idle worker sleeps, `0x2A95E00`, so that part is sound. How much of the four cores is waiting has to be sampled in a running game.
- **The owner's car**, TODO-030, about 0.4 ms by estimate, and a small copy of the corners for the check, 0.25 ms in the forest.
