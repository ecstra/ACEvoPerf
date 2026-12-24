---
name: BUG-023-signs-and-posters-get-sharp-one-to-two-seconds-late-at-speed
kind: bug
description: the game looks once a second at which textures are in view, so at highway speed a sign is passed before it is sharp, and it goes back to blurry within two seconds of leaving the view
updated: 2026-12-24
links: [bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md, build-specs/BUILD-025-textures-on-the-screen-get-their-room-first.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: streaming
reported: 2026-12-24
---

## Problem

The owner on 2026-12-24 at 17:13, with a picture of the sign over the highway to Aachen and Bonn, `highway-sign.webp` in session `order-3-20261224`. "at high speed this poster is blurry. I had to go back and see it being sharp."

## Evidence

- The sign's picture is `signs_albedo.texture`, 2,048 texels. At 17:12:54 the game asked for its coarsest level alone, at 17:12:55 for all of it, and at 17:12:56 it was loaded. At 160 km/h that is 45 to 90 m.
- A pass of the texture streamer runs about every 1.017 s, `docs/systems/texture-streamer.md`, and sees only what the last frame drew.
- By 17:12:59, 3 s after it was sharp, it was back at 256 texels. When the owner came back it took from 17:13:07 to 17:13:11 again.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Find what sets the time between two passes, and what a pass costs | | agent | pending |
| 2 | A fix spec for the owner's ack, more passes, or keeping what just left the view while there is room | | agent | pending |

