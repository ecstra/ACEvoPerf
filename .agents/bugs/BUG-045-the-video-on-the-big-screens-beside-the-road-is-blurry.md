---
name: BUG-045-the-video-on-the-big-screens-beside-the-road-is-blurry
kind: bug
description: the picture on the trackside screens is coarse blocks from near by, since the game's own file holds 64 pictures of 256 by 256 on one sheet
updated: 2026-12-26
links: [docs/history/what-the-c-mod-learned-on-0-9-1.md]
author: ecstra
editor: ecstra
status: open
severity: nit
area: render
reported: 2026-12-26
---

## Problem

The big screen beside the Touristenfahrten car park shows a blurry, blocky video. The owner on 2026-12-26 at 18:09, "I took 2ss one shows blurry videos and other partial map."

## Evidence

- His picture of 18:05:17, session `logs/garage-2-20261226`, from near by.
- The video is a sheet, `content\tracks\common_assets\textures\flipbooks\led_evo_4096_64f.texture`, 2,048 by 2,048 with 64 pictures on it, so 256 by 256 each. Its name says 4,096.
- `acevo_textures.csv` has it loaded at its finest level from 18:04:37 to 18:07:40, so nothing was missing as he took the picture.

## Cause

The game's own file. Neither the texture pool nor the mod has a part in it.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Decide with the better looks whether a player's own machine could make a finer one, since nothing of the game's content ships | | agent | pending |

