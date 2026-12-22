---
name: BUG-009-the-free-roam-map-stutters-and-flashes-when-the-car-starts-moving
kind: bug
description: the map in free roam runs at a lower frame rate and flashes black or grey as the car starts to move, not yet known whether without the mod too
updated: 2026-12-22
links: [docs/research/the-four-fixes-in-the-game-2026-12-22.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: ui
reported: 2026-12-22
---

## Problem

The owner's words on 2026-12-22, "the map in freeroam is at a lower FPS and has stutters (it flashes black/grey or something when i start moving the car)".

## Evidence

- Seen in 0.10.2 with the development build of e800de7, the four fixes on, session `crash-test-1-20261222`.
- The game's log of that session has `Map layers changed` at 14:05:26.989 and `minimap cleanup` at 14:05:42.564, and no error between them.
- In the same day's first session the game ran 67 fps while the map or the menu was open against 84 beside it.

Still open, and asked of the owner, is whether it is the small map on the screen or the full map, and whether a build without the fixes does it too.

## Cause

Not known. The map is drawn by the interface, which runs on Gameface.

## Fix

None yet.
