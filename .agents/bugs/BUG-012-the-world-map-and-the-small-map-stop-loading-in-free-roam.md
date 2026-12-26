---
name: BUG-012-the-world-map-and-the-small-map-stop-loading-in-free-roam
kind: bug
description: after some driving the full map shows only the part loaded before and the small map shows its marks with no map under them, however long the player waits
updated: 2026-12-26
links: [bugs/BUG-009-the-free-roam-map-stutters-and-flashes-when-the-car-starts-moving.md, docs/research/where-the-video-memory-goes-2026-12-22.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: ui
reported: 2026-12-22
---

## Problem

The owner's words on 2026-12-22, "Map doesnt load full? it goes away after i move. and its not loading no matter how long. Even minimap stopped loading..."

## Evidence

- 0.10.2 under PIX with the player build of 50def09, which has none of the four drawing and memory fixes, session `captures-2-20261222`. The owner's screenshot shows the world map's left third drawn and the rest empty but for its marks, and another the small map as marks alone.
- It happened between 17:08:59 and 17:13:19, by the count of captures on the screenshot, so before the hang fix cancelled anything.
- At 17:13:29 the hang fix found 330 texture loads waiting on the full texture pool at once. PIX had stopped the frames to save a capture, which is what set it off.

- **Seen again on 2026-12-26**, session `garage-1-20261226`, a build with all drawing and memory fixes. The owner at 17:58, "The map still had the issue we talked about (it not loading properly, and when it doesn load properly the minimap also follows)". So the small map fills once the large one has.
- He opened the map at 17:46:14.9. The page asked for all car models, the 278 car pictures of BUG-042 took 278 MB within a quarter second, and the texture pool was full with 222 loads waiting until 17:46:17. In that time the pictures handed to the menu's engine went from 23 to 29, and once the waiting was over to 56. The pieces of the map are not among them as far as known, so this is a lead and no proof.
- **The wait is the car pictures.** `garage-2-20261226`, the map opened three times, at 18:05:24.7, 18:06:30.7 and 18:06:50.0, each time with the car pictures loading anew. The pictures handed to the menu's engine stood still for 2.7, 2.7 and 2.4 s and then jumped by 31, 38 and 34 in one reading, each time as the last load that waited for room in the pool was through. The pieces of the map are among them, 8 to 16 tiles each, since their number moves with the map. The owner's screenshot of 18:06:51 has the map half empty, one second into the third wait. He wrote "it takes way longer to load the map on each run now, but it does load fully it seems like".

## Cause

For the seconds after the map opens, known since 2026-12-26. The map asks for all car models, which has the game load 278 car pictures it never shows, 278 MB into a full pool, and the pieces of the map wait behind them. BUILD-050 leaves them out for the map. In `garage-3-20261226` its pieces came within 0.3 s of opening it, twice, where it was 2.4 to 2.7 s, and the owner wrote at 18:22 "Map is instant now."

For a map that stays empty however long the player waits, as on 2026-12-22, still a guess. A load that waits for room in the texture pool goes back on the queue of the same three loading threads that bring in everything else, as BUG-001 found. With hundreds waiting, the map's pieces may never get their turn. The road surfaces and the traffic of BUG-004 may wait behind the same queue.

A development build can settle it. It counts the waiting loads already, and has to show what else is queued and for how long.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Have the test build write down each file the menu asks for and when it came, and drive with the map open | | agent | pending |

## Fix

None yet. If the guess holds, it belongs to the memory step, since a pool that does not run full leaves nobody waiting.
