---
name: BUG-022-the-car-selection-page-keeps-280-mb-of-texture-memory-for-the-rest-of-the-session
kind: bug
description: opening the car selection page before free roam put about 4,400 tiles of 64 KB into the texture tile pool, held by textures the streamer does not look after, and they stayed until the game quit
updated: 2026-12-24
links: [bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md, docs/systems/texture-streamer.md]
author: ecstra
editor: ecstra
status: fixed
severity: bug
area: memory
reported: 2026-12-24
---

## Problem

After the car selection page was open for a second, 280 MB of the 1,222 MB texture pool were gone until the game quit. The free roam drive after it had about 680 MB to share out where the same drive usually has 950, so more of it stayed blurry.

## Evidence

- 2026-12-24, session `order-2-20261224`. The owner left the replay for the menu at 16:11:44 and opened the car selection at 16:11:47.09, for 1.3 s. The page asked for the pictures of 278 car models at 16:11:47.35.
- Within a quarter second the pool went from 12,133 to 16,579 tiles in use, 4,446 more. That is 278 MB, 1 MB for each of the 278 models, which fits one picture each and is not proven.
- The streamer looked after 572 textures before and after, so the new ones are none of its own. They outlived the menu, the loading of free roam and 11 minutes of driving. At 16:23:47 the textures outside its care still held 7,434 tiles, where 2,900 to 3,400 are usual on the same roads.
- In session `textures-1-20261224` the owner went from the replay to free roam without that page, and the pool had 845 tiles in use as the world loaded, 5,272 this time.
- Seen again on 2026-12-24 in session `menu-1-20261224`, made for it. The first opening of the page at 22:32:42 took 4,534 tiles within a quarter second, 16 for each of 278 models and 86 for a badge. The second, ten seconds long, took 86. As free roam began to load, the pool stood at 5,272 tiles, the same as the first time.
- In that session the menu's engine was never handed one of them. The pictures it was handed, the main menu's 1,260 tiles among them, went back within a quarter second of each page's end.

## Cause

The game loads a thumbnail for each car model as the car selection asks for the list of all models, and keeps them in a store of its own. It empties that store as a session starts, and starts free roam another way, in which the emptying is missing. In all game logs kept, the line `Request session start`, which stands for the way with the emptying, comes before 8 of 8 practices and instant races and before none of 52 free roam drives. `docs/systems/ui-engine.md` has the places, BUILD-030 the fix.

With BUILD-030 the emptying gives the memory back, session `menu-2-20261224`. The game let go of 279 pictures as free roam began to load, 4,362 tiles went within a quarter second, and the pool stood at 864 tiles where it had 5,272. In the drive the textures outside the streamer's care held 279 MB in place of 557, and the world had 945 MB to share out in place of 707. The page opened again after the drive had every picture, as the owner saw.

Two earlier answers of the same day were wrong, that the menu's engine keeps the pictures until told to clear them, and that it loses track of them where the page closes early.

## Fix

The cause is the emptying of the store that free roam's start leaves out. Commit 1a5a1cd, BUILD-030, has the game run its own emptying before every world loads.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Find which textures they are and what keeps them, from the calls that take their tiles | | agent | done |
| 2 | A fix spec for the owner's ack | | agent | done |

