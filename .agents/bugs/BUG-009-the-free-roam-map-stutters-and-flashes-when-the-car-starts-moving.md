---
name: BUG-009-the-free-roam-map-stutters-and-flashes-when-the-car-starts-moving
kind: bug
description: the small map on the driving screen in free roam stutters and flashes black or grey two or three times as the car moves off from a stop, with and without the mod's changes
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
- It is the small map on the driving screen and not the full one, as the owner said the same day.

- The old version does it too, as the owner answered after its launch of 2026-12-22, session `crash-test-3-20261222`. "I come to a stop. Then start moving and the map flashes two three times."
- The game's log says nothing at those moments, only `Map layers changed` as free roam loads and `minimap cleanup` as the menu opens.

## Cause

Not known, and the game's own. The map is drawn by the interface, which runs on Gameface.

## Fix

None yet.
