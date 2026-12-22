---
name: BUG-009-the-free-roam-map-stutters-and-flashes-when-the-car-starts-moving
kind: bug
description: the small map on the driving screen in free roam runs at a lower frame rate and flashes black or grey as the car starts to move, not yet known whether without the mod too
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

Still open is whether a build without the fixes does it too. The old build's run of the crash test, BUG-006, can answer that in the same launch.

## Cause

Not known. The map is drawn by the interface, which runs on Gameface.

## Fix

None yet.
