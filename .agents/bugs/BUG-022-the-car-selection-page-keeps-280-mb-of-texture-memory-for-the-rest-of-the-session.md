---
name: BUG-022-the-car-selection-page-keeps-280-mb-of-texture-memory-for-the-rest-of-the-session
kind: bug
description: opening the car selection page before free roam put about 4,400 tiles of 64 KB into the texture tile pool, held by textures the streamer does not look after, and they stayed until the game quit
updated: 2026-12-24
links: [bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md, docs/systems/texture-streamer.md]
author: ecstra
editor: ecstra
status: open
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
- Seen once. No other session whose game log is kept opened the page.

## Cause

Read on 2026-12-24 from the game's pages, its exe and the documentation of the menu's engine, and not yet shown in a launch. The list of the page gives each car model its thumbnail, a file of 1,048,576 bytes. The engine keeps pictures no page uses any more until the game has it clear them, and the game never does. `docs/systems/ui-engine.md` has the places, BUILD-030 the fix.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Find which textures they are and what keeps them, from the calls that take their tiles | | agent | done |
| 2 | A fix spec for the owner's ack | | agent | done |

