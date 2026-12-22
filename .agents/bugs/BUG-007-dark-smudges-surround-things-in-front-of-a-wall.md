---
name: BUG-007-dark-smudges-surround-things-in-front-of-a-wall
kind: bug
description: in free roam a soft dark veil surrounds vents, pillars, sign posts and the wiper, with and without the mod's changes
updated: 2026-12-22
links: [docs/research/visual-upgrades-for-later.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: graphics
reported: 2026-12-22
---

## Problem

A soft dark smudge surrounds things that stand in front of a surface, as if everything had a layer of dark veil.

## Evidence

- 2026-12-22, 0.10.2, the owner's screenshots at 2739, 6086 in the cockpit, around a vent, a pillar and the wiper, with the development build of e800de7.
- The same day with a development build of `0.5`, which changes nothing in the picture, the owner saw it around a sign post too. So it is the game's own.

## Cause

Not known. It looks like the ambient occlusion, which takes 0.18 ms a frame.

## Fix

None yet. It belongs with the visual work after 80 fps.
