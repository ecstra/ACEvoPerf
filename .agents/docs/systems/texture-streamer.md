---
name: texture-streamer
kind: doc
description: how the texture streamer shares out the pool on 0.10.2, why the ground runs it over, and the 0.9.1 findings still to recheck
updated: 2026-12-25
links: []
author: ecstra
editor: ecstra
---

# Texture streamer

All but the first section was learned on 0.9.1, so each behaviour needs rechecking on 0.10, whose patch notes
claim a streamer hysteresis fix (a priority bonus for resident tiers and a grace period before a drop)
and a new pool sizing strategy with a safe margin on lower end cards.

## On 0.10.2

Read on 2026-12-22 from the exe, stamp `0x6B22C5E3`, and from a full memory snapshot of a jammed loading screen. RVAs from the exe's base.

- The renderer calls the streamer each frame at `0x2181120`. A second after a pass ended it marks the next one as due, sooner where the pool runs over, and `0x21842E0` hands the pass, `0x21885D0`, to the loading threads as a job of their own.
- **A pass that starts while any loading job is unfinished only drops.** The one that starts with none loads too. The log calls the two `Streaming kick Out` and `In`. The game asks for that count at `0x2184818` through `0x165158`, and nowhere else in the exe. Any job counts. In free roam a third of the passes came with some open, mostly two or three, BUG-023.
- What the mod does about it since BUILD-033. `acevo-texture-loads` stands at that call through `texture_loads` in `acevo-hook`, and the game hears of none where 64 or fewer are open. The game itself starts no second load for a texture whose load is under way, `0x217C2D0`, and counts the tiles such loads still wait for as used, `0x2189CE2`.
- The second between two passes is a whole number at `+0xE0` of the streamer, the time of the next one is at `+0x38`, and the 128 textures a pass loads at most are at `+0xE4`.
- **The share.** From the pool's size a pass takes away 1,024 tiles, 64 MB, and all that textures outside its care hold or wait for. What is left it gives out by rank. So in steady driving the pool stands at its size less 1,024 tiles.
- A texture not granted its level keeps it for 2 s, then falls to its coarsest, `0x1EA3500`. A load under way for a level no longer granted is cancelled through the same flag the mod's hang fix sets.
- A load takes its tiles one at a time at `0x1EA02D0` and keeps those it has while it waits for the next. The wait has no end of its own.
- **Then a loading thread places them.** `0x21AEA70` steps a batch of up to 8,191 loads through its stages. In the first one it goes over them and hands each texture's tiles to the driver, `UpdateTileMappings` through `0x2083970`, called at `0x21AECEB`, on a queue of its own at `+0xC0`. After the last it has the card signal, waits for that in the second stage and asks for the data in the third. The function gets the pool's stretches as entries of 24 bytes, the kind, the first tile at `+0x08` and how many at `+0x10`, and the texture's regions as 32 bytes with how many tiles at `+0x10`. The frame's own thread uses the same function at `0x20AB5D7`, and the third caller is `0x1EB133C`.
- The driver keeps a lock through each such call, and any call of the frame's into the driver may wait for it, up to 50 ms, BUG-034. What the mod does about it since BUILD-040. `acevo-tile-parts`, through `tile_placing` in `acevo-hook`, stands at the loading thread's call and hands the same tiles over in parts of some half a millisecond. Each part names the whole region and has the driver skip the rest, kind 2 of a stretch.
- **A tile that changes its kind is what takes long.** The pool is one memory for all textures. On NVIDIA a tile that goes from a BC7 texture to one of `R32_UINT`, `R32_FLOAT` or `R8G8B8A8` costs the driver 0.12 ms on the owner's card outside of the game and 0.5 to 2 ms in it, where others cost some microseconds. `R16_UINT`, `R16G16_UINT` and `R32G32_UINT` do not. In the game the ground's heights are the ones that meet it, in calls of 14, 25 and 81 tiles, and any other uncompressed texture with four bytes a texel would. AMD and Intel were not tried. BUILD-040 has the measurements.
- **The ground stands outside.** `0xC9E900` picks a level for each square of 2,048 m by the ground tiles drawn in it, and loads or drops it at `0x1EA7230` and `0x1EA3500` without a look at the pool. The finest level of a square's heights is 1,156 tiles in one go, 72 MB.
- The streamer lies 0x228 before the mesh streamer's budget block. Its counts are in `layout` of `crates/acevo-sys/src/game.rs`, and a development build writes them to `acevo_streamer.csv`.

How a pass ranks, read on 2026-12-24 from the same exe and from the memory snapshot of the loading screen of 2026-12-22.

- A pass takes every material near the camera with its distance, and every texture of those. A texture asks for each of its levels up to the finest it wants, and each ask has a rank. The asks are sorted by it, `0x2189730`, and granted from the top until the room is used up. The list stays in memory until the next pass, at `+0x50` of the streamer, the granted ones first.
- **The class of a material picks the rank.** It comes from the material's number at `+0x278`, where 6 is none. A rank falls to zero with the distance given, and each finer level costs the last number.

| Class | Rank at the camera | Falls to zero at | Each level less |
|---|---|---|---|
| The player's car, flag 4 | 60,000 | never | 500 |
| Flag 0x10, number 1 | 40,000 | 500 m | 200 |
| Flag 0x8000, number 5, road surfaces and their decals | 35,000 | 300 m | 150 |
| Flag 0x2000, number 3 | 25,000 | 150 m | 250 |
| Any other | 15,000 | 200 m | 300 |
| Flag 0x4000, number 4 | 10,000 | 100 m | 600 |
| Flag 8, number 0 | 8,000 | 80 m | 500 |

- **What the card saw.** A pass of its own, `TextureFeedback`, notes for one pixel in 256 which texture it shows and how fine it needs it. Road surfaces and any other material go by that where the card saw them in the last 60 frames. Up to the detail the card needs their rank is then 25,000 plus half the pixels, less 100 a level, and finer levels are asked for by distance as if nothing was seen. The other classes never look at it. Many shaders report nothing, the player's car and the traffic's trucks among them.
- **What the card did not report still asks for everything.** Such a texture goes by its distance alone and asks up to its finest level. A road surface behind the camera so ranks at 35,000, above the same road in front of it, which goes by what the card saw at about 25,000.
- A level that is loaded gets 2,000 on top, so it does not come and go.
- The ground's materials are entered each frame with a distance of 65,000 m, `0xC9E3F9`, and are ranked by what the card saw.
- **The distance comes in steps.** Most materials carry the number of a model step instead, which stands for 0, 50, 200, 500 m and so on, so everything drawn at its finest step has the same rank, near or far.
- **The room is promised twice.** The share leaves out what textures hold that ask for nothing, their coarsest levels, which are never given back. So the loads reach the margin before all that was granted is there.
- **The loads.** The textures load in the order of their first granted ask, each up to all it was granted, 128 a pass at most, `0x217C2D0`. A load is held against the whole room less the tiles all of the streamer's textures hold, the idle ones too. So whatever was granted last is left out, for as long as the room is short. A level that is no longer granted is dropped after 2 s, the 2,000 at `+0xF0`.

Recorded on 2026-12-24 over the owner's replay and a drive, session `textures-1-20261224`, a pool of 1,222 MB and about 950 MB to share out.

| Granted, on average over the replay | MB |
|---|---|
| The player's own car, 256 textures, the driver's shoes and the seats among them | 468 |
| Road surfaces that never report | 127 |
| Plants near the road, flag 0x2000 | 124 |
| Other textures off the screen that did report before | 73 |
| Other textures that never report | 46 |
| On the screen, as fine as the card needs | 53 |
| On the screen, finer than it needs | 70 |

- 70 to 170 MB of what was granted was not loaded at any moment, also after 28 s of standing still. Textures that asked for nothing held 65 to 130 MB, which accounts for it.
- 17 of 100 reported pixels showed a texture coarser than they needed.

What the mod does about it since BUILD-025. `acevo-texture-order` stands at the sorting of the asks, the call at `0x218972B`, through `texture_order` in `acevo-hook`.

- It reads every texture the streamer looks after and what the card saw of it, and writes a rank of its own into each ask. The game then sorts, grants and loads as before. The rule has the higher rank first and of equal ranks the coarser level, `0x218AFC0`.
- The ranks make thirteen places of 5,041 each. From the first on they are the coarsest level of everything, the player's car up to 512 texels, what the card saw in the last 60 frames up to the detail it needs, the car up to 1,024, what never reports up to 512, the rest of what one sees of the car, one level more than the card needs, what it saw in the last 600 frames, what never reports up to 1,024, the rest of what nobody sees of the car, the rest of what never reports, what the card saw longer ago, and all that is finer than it needs. `rule.rs` of that crate has them.
- What nobody sees of the car at its finest is told by the texture's path, since BUILD-029, `hidden.rs`. It is all under `content\characters\`, and under `content\cars\` the folders `damage_dirt`, `textures\alcantara` and `textures\noise`, but for glass and the windshield. The mod reads each path once, since a texture's key is the hash of it.
- What a texture needs is the most of its last eight passes on the screen and two levels more, `needs.rs`. The card reports the finest need among one pixel in 256 of the frame, which jumps from frame to frame, and by the larger of the two directions a pixel spans, while the game filters along that one, 8 times at its high setting. So its word is up to three levels too low for ground at a flat angle.
- A texture the card never saw has 65,535 for the frames since. The count stops there, so after about 18 minutes at 60 frames a second a texture counts as never seen again.
- The coarsest levels come first of all, and among them a texture goes by the next level it lacks. Their order is the order of the loads, so a texture on the screen that is short loads before one that is only missing its finest.
- The tiles of textures that ask for nothing are taken off the count the asks are granted from, `edi` at `0x2189900`, right after the sorting on the same thread. The loads are still held against the whole room. Taken off the room itself they counted twice, and in the first launch of 2026-12-24, session `order-1-20261224`, 12 of 100 of the car's textures stayed coarse for it.
- The game keeps no distance to go by. `0x21842E0` takes the finest model step the main view draws of each mesh, from the list `0x2139020` fills, and 0, 50, 200, 500 m and so on stand for it at `0x37D6978`. A mesh the main view does not draw asks for nothing.

What it does since BUILD-020. Since BUILD-021 the two finest levels of the heights no longer come through the pool at all, as `docs/systems/the-free-roam-ground.md` says, so the ground asks it for 120 tiles a square at most.

- `acevo-ground-room` stands at the ground's two loads through `ground_loads` in `acevo-hook`. A level that does not fit with 256 tiles to spare is held back, which the game reads as no load under way, so it asks again on the next frame. The mod's answer also takes the place of the 1,024 at `0x21898D2`, so a pass keeps the tiles of every waiting square free on top, for 10 s at most.
- `acevo-tile-wait` cancels a wait once the pool has been full for 5 s in a row, 20 s for a texture's first load. The loop at `0x1EA02D0` holds the texture's count of tiles in `r12`, 8 bytes past its level, which is -1 before the first load.
- A first load that is cancelled leaves its texture with nothing. The ground and the streamer ask for theirs again. Other textures are loaded once, so theirs may stay missing.

The rest of this doc is 0.9.1.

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

