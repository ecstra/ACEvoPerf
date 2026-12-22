---
name: BUG-014-a-replay-slows-down-as-the-crowd-comes-into-view
kind: bug
description: at the Red Bull Ring a replay fell from about 90 fps to 34 while the people at the start were in view, all of it graphics card time in the depth and the main pass
updated: 2026-12-22
links: [todos/TODO-014-the-drive-that-verifies-every-fix-before-anything-merges.md, plans/free-roam-at-80-fps.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-22
---

## Problem

The owner's words on 2026-12-22, "holy smokes the replay was lagging as soon as people were in the view at the beginning for some reason".

## Evidence

- 0.10.2 with the development build of e94d849 and all four fixes, Red Bull Ring, a race of 10 laps, DLSS at Balanced, session `verify-1-new-20261222`. Whether the old version does the same is not known.
- From 20:12:06 to 20:12:11 the replay ran at 33.6 fps with a median frame of 39.3 ms, all of it the graphics card's. A lap before it ran above 90.
- The main pass took 12.6 ms a frame on average and 25 at worst, against 2.6 while racing. The depth pass took 7.8 and 17.6 at worst, against 0.7. The fog went from 0.9 to 2.7.
- The texture pool was at its usual 19,168 tiles with no load waiting, so it is not the textures. Video memory rose from 4,339 to 4,723 MB as the replay cut between its cameras.

## Cause

Not known. The depth pass grew eleven times over, which points at the number of triangles, so the people may be drawn in full detail at any distance, or each with a draw of its own. A capture of that moment shows it.

## Fix

None yet. People stand at every start line and in the villages of free roam, so this counts for the stable 80 fps too.
