---
name: BUG-023-signs-and-posters-get-sharp-one-to-two-seconds-late-at-speed
kind: bug
description: the game looks once a second at which textures are in view, so at highway speed a sign is passed before it is sharp, and it goes back to blurry within two seconds of leaving the view
updated: 2026-12-25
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

- 2026-12-25, from the recordings `people-1-20261224` and `car-1-20261224`, two passes of the replay and a drive. 1.7 to 2.4 of 100 pixels are short of their detail. Of those whose finer level was granted, 52 to 71 of 100 stand in a pass that started with a loading job open, 26 to 41 are on their way as they should be, and 1 to 7 wait for room in the pool, `logs/tools/late_split.py`.
- A third of all passes start with a job open, 34 to 41 of 100. In the middle it is 2 or 3 jobs, in 81 to 83 of 100 of them five at most, and hardly any of them wait for tiles, `logs/tools/late_jobs.py`.
- 2026-12-25, 09:05, with BUILD-033, which cures the first cause below. In the replay 0.5 of 100 pixels are short in place of 1.7, and of the signs' 6.9 in place of 11.6. On the highway 16.8 of 100 of the signs' pixels were still short, and 8 signs a minute left the view before they were sharp, `logs/tools/late_time.py`. So the second cause is what is left.

## Cause

Two rules of the game, read on 2026-12-25 from the 0.10.2 exe.

- **One open job stops all texture loads for a second.** As a pass comes due the game asks how many loading jobs are unfinished, `0x2184818`, and unless there are none the pass only drops textures. Any job counts, a model or a piece of the world too. Nothing else in the exe calls that count, `0x165158`.
- **A pass comes one second after the last one ended.** The seconds are a whole number at `+0xE0` of the streamer and the time of the next pass is at `+0x38`, both used at `0x2181120`. At most 128 textures load in a pass, `+0xE4`. A pass takes about 15 ms on a loading thread, by how often the recordings caught one running. What it costs the game's own thread is not measured.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Find what sets the time between two passes, and what a pass costs | | agent | done |
| 2 | A fix spec for the owner's ack, more passes, or keeping what just left the view while there is room | | agent | done |
| 3 | Measure what a pass costs the game's own thread, then look more often than once a second | | agent | pending |

