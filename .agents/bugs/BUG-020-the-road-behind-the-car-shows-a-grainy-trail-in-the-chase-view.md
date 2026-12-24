---
name: BUG-020-the-road-behind-the-car-shows-a-grainy-trail-in-the-chase-view
kind: bug
description: from behind the car the road it just drove over is grainy and sharp in the shape of a fan, while the road around it is smooth, with and without the mod's fixes
updated: 2026-12-24
links: [bugs/BUG-007-dark-smudges-surround-things-in-front-of-a-wall.md, docs/history/what-the-c-mod-learned-on-0-9-1.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: dlss
reported: 2026-12-24
---

## Problem

Seen from behind the car while driving, the road beside and below it carries a grainy trail in the shape of a fan, as if the car left a ghost of itself. The road around the trail is smooth, almost blurred. The owner on 2026-12-24 at 12:10, "you can also see the ghost trail of the car in thies image clearly, it is ruining the road as well somehow? the same dark veil issue?"

## Evidence

- 2026-12-24, the owner's screenshot with every fix left out, session `pass-2-no-fixes-20261224`, `trail-behind-the-car.webp`. The trail starts at the mirrors, widens to the lower edge of the picture and has the asphalt's grain, which the road beside it has lost.
- The same day with every fix on, session `pass-1-every-fix-20261224`, picture `0182000.bmp`, the same trail. So it is the game's own and none of the fixes' doing.
- On 0.9.1 and 0.10 the owner saw the car's two antennas blend into one doubled one in the same view, gone with DLSS off. Whether the trail goes with DLSS off too was not tried.

## Cause

Not known. The trail lies where the car hid the road a moment ago. A picture put together from the last few frames, as DLSS does it, has nothing to go by there, so it would show the road raw, while the road it has seen for longer is smoothed. Then the smoothing of the rest at speed is as much the fault as the trail. That is a reading of two pictures, and nothing is measured yet.

It is not the dark veil, BUG-007, which darkens a wall right behind a thing in front of it and is most likely the shading of corners.

## Fix

None yet. It belongs to the step of the plan with the smearing around the car.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | One picture of the same second with DLSS off, to see whether the trail goes with it | | agent | pending |
| 2 | The movement of the road the game hands to DLSS, held against what the road does in the picture | | agent | pending |
| 3 | A fix spec for the owner's ack, or a note that it is the game's or NVIDIA's to fix | | agent | pending |

