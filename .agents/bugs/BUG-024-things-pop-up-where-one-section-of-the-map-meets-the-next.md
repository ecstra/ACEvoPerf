---
name: BUG-024-things-pop-up-where-one-section-of-the-map-meets-the-next
kind: bug
description: driving through free roam the owner sees things pop up at random at the edges of each section of the map
updated: 2026-12-24
links: [bugs/BUG-017-things-show-in-the-wrong-place-and-shape-after-a-jump-then-pop-right.md, docs/systems/the-free-roam-ground.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-24
---

## Problem

The owner on 2026-12-24 at 17:18, in chat. "the random popover at edges of each section or something."

## Evidence

- No picture and no place yet, nor whether it is the ground, the plants or the buildings that pop.
- The ground's map is cut into squares of 2,048 m, and the game's log says when one is added or removed for its physics, `Terrain heightfields`. Whether the popping falls on those is not looked at.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The owner names a place, or takes a picture, and the recorder's files of that second are held against it | | agent | pending |
| 2 | A cause | | agent | pending |
| 3 | A fix spec for the owner's ack | | agent | pending |

