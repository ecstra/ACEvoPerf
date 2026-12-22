---
name: BUG-012-the-world-map-and-the-small-map-stop-loading-in-free-roam
kind: bug
description: after some driving the full map shows only the part loaded before and the small map shows its marks with no map under them, however long the player waits
updated: 2026-12-22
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

## Cause

A guess to check. A load that waits for room in the texture pool goes back on the queue of the same three loading threads that bring in everything else, as BUG-001 found. With hundreds waiting, the map's pieces may never get their turn. The road surfaces and the traffic of BUG-004 may wait behind the same queue.

A development build can settle it. It counts the waiting loads already, and has to show what else is queued and for how long.

## Fix

None yet. If the guess holds, it belongs to the memory step, since a pool that does not run full leaves nobody waiting.
