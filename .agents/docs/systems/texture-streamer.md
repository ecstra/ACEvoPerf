---
name: texture-streamer
kind: doc
description: how the texture streamer picked what to load on 0.9.1, the feedback flip, two ranking faults and camera cut passes, all to recheck on 0.10
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
---

# Texture streamer

Everything here was learned on 0.9.1, so each behaviour needs rechecking on 0.10, whose patch notes
claim a streamer hysteresis fix (a priority bonus for resident tiers and a grace period before a drop)
and a new pool sizing strategy with a safe margin on lower end cards.

## A kick

- The streamer runs a pass, a kick, about every 1.017 s. Demand is one frame and nothing carries over.
- Every (texture, level) gets a 16 bit priority from a material distance table or from GPU feedback.
  Records are admitted in priority order against the pool budget, stopping at the first that does
  not fit. There is no hysteresis.
- An admitted texture below its level loads if the load gate has room, the pool's free tiles minus
  pending minus a 1024 tile margin. A texture above its admitted level, or not admitted, drops at once.
  Drops come after the same kick's loads, so they never make room for them.
- A kick starts at most 128 loads, and none at all if the Resource Manager had any unfinished job
  when the kick was scheduled.

## Priority tables

- The player's car and driver (flag 0x4): 60000 minus 500 per level, at any distance.
- Levels GPU feedback asks for: 25000 plus half the sample count, up to 40000.
- Everything else: a value that falls to zero with distance, by default 15000 over 200 m. No material
  carried the vehicle category on 0.9.1, so AI cars ranked like trackside props.

## The feedback flip

- 17 material shaders measure detail with `GetDimensions(0)` of the view in the texture's slot, which
  the engine swaps for each loaded level. The kick reads that answer as if it were measured against
  the full texture.
- So a texture whose finer level fits the budget cannot settle. Coarse loaded, it asks for the finer
  level. Fine loaded, it asks for the coarse one. Load, drop, every two kicks.
- Parked at the Nürburgring that was 12 to 19 MB/s of repeated tile reads and about 1.2 fps. The old
  fix refused the drop of a texture seen flipping, guarded by the 1024 tile margin. The shader's
  reading stops at zero, so correcting the conversion instead would stop textures sharpening.

## Two ranking faults

- A texture drawn by several objects keeps the lowest of their priorities. On the grid the player's
  livery ranked as an AI copy of the same car and dropped to its coarsest level. The old fix sorted
  the other way so the highest request won.
- A load starts only if every level between the current and the admitted one fits the gate at once,
  and a skipped attempt still counts against the 128. Big textures waited at their coarsest level
  while small ones took the room, the livery for 72 kicks. The old fix loaded the levels that fit.

## A full pool

- At 1024 MB on a 6 GB card the pool ran full in normal play, 14,800 to 15,300 of 16,384 tiles, with
  about 120 loads turned away on every parked kick. In a 30 car race the player's car and driver held
  487 MB of it at the top rank. Ranking the car lower frees room the track takes, not the AI cars,
  and ranking AI cars as cars takes the room from the track.

## Camera cuts

- A camera cut (a showcase shot change or a camera mode change) and the UI waiting on a texture both
  force a kick at once, and the next waits the full second. While driving only camera mode changes
  and pit exits force one.
- The forced pass loads for the new shot first and drops the old one after. At 1024 MB a car shot
  pushes the track out, so a cut back settles in about three passes. The car drops whole at each cut
  away and its livery took 1.2 to 2.3 s to come back sharp.
- After page and scene loads the UI forces a pass every UI frame, each with loads off.

## Open on 0.10

- Whether the flip, the lowest rank and the whole step rule survive. A priority bonus for resident
  levels was weighed on 0.9.1 and not built, and 0.10's patch notes describe one.
- Textures blurring at random in free roam on plain 0.10.1.

Sources are the C++ mod's brain, `docs/research/texture-streamer-flip-2026-09-13.md`,
`docs/research/texture-streamer-overload-2026-09-13.md`, `docs/research/texture-streamer-camera-cuts-2026-09-14.md`
and `decisions/DEC-017-streamer-reload-fix-refuses-the-drop.md`.

