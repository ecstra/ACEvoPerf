---
name: BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full
kind: bug
description: other cars and the ground under the grass stay blurry in free roam while video memory sits unused, with the fixed 1 GB tile pool full
updated: 2026-12-22
links: [bugs/BUG-001-the-game-hangs-after-free-roam-with-its-resource-manager-spinning.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: graphics
reported: 2026-12-13
---

## Problem

In free roam, textures on other cars stay blurry and the ground under the grass is always blurry, while about 700 MB of the video memory budget sits unused. The owner saw it on 2026-12-13 on the reference machine at Ultra view distances, a traffic fire truck among the blurry cars.

## Evidence

- The free roam baseline had video memory at 4.2 to 4.3 GB of a 4.9 to 5 GB budget while textures blurred.
- At startup the game logs `[Tile Pool] sized to 1024 MB`, a fixed heap for the tiles of streamed texture tiers, sized the same whatever the budget.
- At the 19:47 hang the tile pool held 16,384 of its 16,384 tiles of 64 KB in use (BUG-001). A full tile pool leaves no room for a sharper tier of any texture until another is dropped.
- Not yet seen: how full the tile pool runs while driving, and whether the blurry textures are the ones waiting for tiles.
- 20:24, a free roam exit logged 150,723 passes of texture loads waiting on a tile in 10 s, so the pool was full then.

- 21:12, the first launch of the pool diagnostics at the game's own sizes, the tile pool at 1024 MB. At the menu it held 101 tiles, 6 MB. Ten seconds after free roam loaded it held 15,360 of 16,384 tiles, 94 percent, and it stayed at 94 to 100 percent for the whole 2 min 15 s drive, full at 21:15:10 to 21:15:20, when texture loads passed through the tile wait 6,052,136 times in 10 s with the frames moving. Free roam ran 57.4 fps on average with a 29.0 fps 1 percent low and 17.0 ms GPU busy, and video memory stood at 4.16 to 4.40 GB of a 4.86 to 5.05 GB budget. In the full stretch the frame took 18.1 ms against 17.0 ms just before. The owner's screenshots show the ground under the grass blurry. The logs are in `logs/pools-1-20261213/`.
- 21:29, the second launch at the game's own sizes, the same route. The tile pool reached 15,341 tiles, 94 percent, ten seconds after free roam loaded and held 92 to 100 percent, full at 21:32:21 to 21:32:41 with 11,198,613 and then 8,092,324 passes through the tile wait in two 10 s stretches. Free roam ran 54.7 fps on average with a 27.7 fps 1 percent low and 17.6 ms GPU busy, a stretch after the full one 43.8 fps at 23.5 ms. Video memory stood at 4.29 to 4.44 GB while the budget fell as low as 4.79 GB, leaving 350 to 680 MB. The owner's screenshots show the ground under the grass sharp in one place and the forest floor smeared in another, taken just after the pool was full. The logs are in `logs/pools-2-20261213/`.
- 21:35, the first launch with the tile pool at 1280 MB through the game's own `tile_pool_mb`. The game logged `[Tile Pool] sized to 1280 MB (20480 tiles)` and skipped its texture sizing. The streamer filled it to the same 94 to 95 percent, 19,300 to 19,500 tiles, full once, with 1,456,870 passes through the tile wait in 10 s against 6 to 11 million at 1024 MB. Video memory stood at 4.54 to 4.71 GB of a 4.86 to 4.99 GB budget, never over it, and shared memory rose only from about 865 to 875 to 898 MB. Free roam ran 37.3 fps on average with a 20.3 fps 1 percent low and 25.7 ms GPU busy, against 17 ms in the two launches before, the first minute 40.1 fps and the second 33.9. The owner saw the blur for a second before the textures loaded, and the frame rate fall. Whether the pool or a hot laptop did it waits for the repeat. The logs are in `logs/pools-3-20261213/`.
- 21:40, the repeat at 1280 MB. The pool held 19,134 to 19,721 tiles, 93 to 96 percent, full once with 3,603,378 passes in 10 s. Free roam ran 38.2 fps on average with a 21.1 fps 1 percent low and 25.6 ms GPU busy, as in the launch before. The GPU logged from `nvidia-smi` held 1747 MHz throughout at 67 to 80 C and 81 to 114 W, with no power or thermal slowdown, so heat did not cause it. Video memory stood at 4.58 to 4.71 GB of a 4.93 to 5.06 GB budget. The owner saw blurry textures again, and his screenshot shows the ground beside the road smeared. The logs are in `logs/pools-4-20261213/`.
- Taken together, on the reference machine a 1280 MB tile pool costs about 8.5 ms of GPU time a frame, 17 to 25.6 ms, with video memory at 93 to 95 percent of the budget and shared memory up only about 30 MB, and it does not clear the blur. A bigger pool is not the fix on a 6 GB card. A guess to check is that near the budget the driver places something the GPU reads every frame in system memory.
- 21:47, the launch with DirectStorage's GPU decompression disabled through the proxy before the game's first factory call, at the game's own sizing. The game's own memory report put its other objects at 120 MB at the menu against 380 MB in every launch before, and at 407 to 416 MB in free roam against 669 to 680 MB, so DirectStorage held about 260 MB for GPU decompression. The free roam load streamed its track resources in 14.21 s, no slower than before, so the game's requests do not use GPU decompression, which fits the package storing its streamed `.texturemips` files plain. With more free at startup the game's own rule gave a remainder of 3056 MB, so 1222 MB for textures and for meshes, past its 100 MB dead zone, and the tile pool was remade at 1222 MB, 19,552 tiles. It held 93 to 96 percent, full once with 300,495 passes in 10 s. Free roam ran 54.6 fps on average with a 26.9 fps 1 percent low and 17.4 ms GPU busy, as at 1024 MB, with video memory at 4.20 to 4.42 GB of a 4.82 to 5.06 GB budget and the GPU at 1747 MHz with no slowdown. The owner found it smoother, and two of his three screenshots show sharp ground at spots that were blurry in the launches at 1024 and 1280 MB. The logs are in `logs/pools-5-20261213/`.
- So a bigger tile pool costs frame time only where it leaves the budget short, 1280 MB at 93 to 95 percent of the budget against 1222 MB with about 690 MB still free, and DirectStorage's GPU decompression memory is the room to grow it without that cost.
- The mesh budget block's words at `+0x80` to `+0xB8` held two pointers, a third that came and went, the 1118 MB budget, a word of 10 and 2000, a 1, and two counts that moved while driving up to 1439 and 1035. None of them is the meshes' use in bytes.
- 2026-12-17 on 0.10.2, the first graphics change in free roam logged `[Tile Pool] remainder 1407 MB -> texture pool 562 MB (was 1136)` and the next ones 512 MB, and the owner saw the textures go to mush at once, as `docs/research/free-roam-vegetation-split-2026-12-17.md` says. 0.10.2 still sizes the pool from what is free at the change and never grows it back.
- 2026-12-22, the owner's PIX captures. The Nürburgring frame, taken after two graphics changes, had the pool at 562 MB while the game's own heaps held about 900 MB less than in free roam. In free roam two terrain height textures were mapped with 98 MB each of the 1,158 MB pool, and 460 MB outside the pool was lost to small mesh buffers rounded up to 64 KB. `docs/research/where-the-video-memory-goes-2026-12-22.md` has the whole map.
- 2026-12-22, the cause of the pool halving at a graphics change, read from the 0.10.2 exe. The game counts while the old renderer still waits in its queue of memory to free, and takes 800 MB off for a world that is already loaded and counted. BUILD-014 freed the old renderer first and lowered the reserve by what the world holds, and BUILD-018 corrects the count without freeing anything, since the early freeing is suspected of a hang (BUG-006). The textures that stay blurry with the pool at its full size are the part still open.
- 2026-12-22, 20:01 to 20:07, a drive with all four fixes and a pool of 1,262 MB, 20,192 tiles, the logs in `logs/verify-1-new-20261222/`. It shows two states one after the other.
- **The pool at its own limit.** Eight seconds after free roam loaded it held 19,182 tiles, all but about 1,024, and stayed there. That is the margin of 64 MB the streamer keeps. No load waited. The owner found everything blurry half a minute in, his own car too, and sharp at once when he went to another part of the world. Video memory stood at 4,187 to 4,316 MB of a 5,044 MB budget meanwhile, so about 730 MB lay unused.
- **The pool jammed.** At 20:04:49 it held 20,192 of 20,192 tiles for 7.5 s and cleared by itself. From 20:06:03 it was full again for 59 s, 49 of them with the frames going on, while loads passed the tile wait about a million times a second. The game went to the menu at 20:06:52, stood still for 15 s, and went on once the mod cancelled 191 loads.
- The mod's fix waits for the frames to stop, so it leaves a jam alone while the game still draws. A rule that looks at how long the pool has been full with a load waiting would end it within seconds, and the freeze on leaving with it. The same jam is a likely cause of BUG-011 and BUG-012.
- 2026-12-22, read from the 0.10.2 exe and from the full snapshot of the jammed loading screen of 20:33, `logs/verify-3-old-20261222/jam.dmp`, whose pool was 630 MB. The rules are in `docs/systems/texture-streamer.md`.
- Four loads were stuck, for 17 tiles in all. The 2,969 textures held every one of the 10,080 tiles.
- **Two height textures of the ground held 1,565 tiles each, 196 MB of the 630.** That is their finest level, at half a metre a texel over 2,048 m, though only the ground near the car is drawn at it.
- 8,509 tiles belonged to textures the streamer does not look after, the ground's among them, so it had 530 tiles, 33 MB, to share out. Nearly all of its own were at their coarsest already, so its passes, which still ran every second, had nothing left to drop. A pool of that size cannot hold free roam at that spot.
- **The ground's finest level is loaded without a look at the pool.** One of them takes 1,156 tiles at once, more than the 1,024 the streamer keeps free. So each time the car comes near another square of the ground the pool runs over, and the streamer's own textures give way within some seconds. That fits the short full stretches in every drive. The owner's start in free roam lies where two squares are at their finest, which fits the blur there and the sharp car once he was elsewhere.
- Not explained yet is the jam of 20:06 with 1,262 MB. In its 15 s before, while the car drove, the pool only grew, with none of the drops a pass makes each second. Either the streamer's pass hung or it had nothing left to drop. `acevo_streamer.csv` of the development build tells the two apart.
- 2026-12-22, 21:51 to 21:59, a drive over many roads with that file, `logs/verify-5-jam-20261222/`, a pool of 1,222 MB and two car resets that went well. The pool ran full twelve times, for 0.25 to 5 s, and cleared by itself. **Each stretch began with the textures outside the streamer's care growing by 72 to 75 MB within a quarter second**, from about 300 to 375 MB, which is one square of ground at its finest. They did not grow over time.
- The streamer had 730 to 885 MB to share out all along, and its passes took half a second at most. So nothing left to drop is ruled out for a pool of this size, and what is left for 20:06 is a pass that hung. It came back the moment the mod cancelled the waiting loads. BUILD-020 has the fix.
- 2026-12-22, 22:41 to 22:48, the same kind of drive with BUILD-020, `logs/verify-7-room-stock-20261222/`. The pool never filled, so the jam is off the list. **The blur is still there**, the owner says, and the numbers say why. The streamer had 716 to 890 MB to share out and used all of it, yet only 40 to 45 percent of the finer levels its textures asked for fitted, 49 in the drive of 21:51. Of the video memory budget 683 MB lay unused at the same time on average, and never less than 529. What is left of this bug is room, so it waits on the video memory step of the plan, which has to keep clear of the slowdown the 1280 MB launches of 2026-12-13 showed near the budget.

## How the game sizes its pools

Read from the 0.10.1 exe, RVAs from its base.

- At startup the tile pool is made at 1024 MB, 16,384 tiles of 64 KB, through RVA `0x1E92A30`, which logs `[Tile Pool] sized to`.
- Then RVA `0x1ED5E50` sizes the mesh budget (RVA `0x1E842C0`) and the texture pool (RVA `0x1E844B0`) from a remainder, the budget less what is in use at that moment.
- The texture pool is `0.8 x 0.5 x remainder`, clamped between a floor of 512 MB (a global at RVA `0x672CE2C`) and a cap at `+0xD3CC` of the streaming object, 1433 MB in the 19:47 session. The 0.8 holds 20 percent of the remainder back as a margin, and the 0.5 splits the rest evenly with the meshes.
- The result is applied only where it differs from the current size by 100 MB or more. On the reference machine the remainder at startup is 2797 MB, which gives 1118 MB, 94 MB over the 1024 MB the pool starts at, so in most sessions the pool stays at 1024 MB. It was resized only in the two sessions whose remainder was 2897 MB, to 1158 MB.
- The sizing runs at startup and after a video settings change, never at a load, so a settings change mid session shrinks the pools for good, to 512 MB and a 448 MB mesh budget in the 17:41 session.
- The `tile_pool_mb` flag skips the sizing and `force_canonical_pool_sizes` takes the cap, both off by default.
- In free roam the game's own report puts video memory at 4.4 GB of a 5.0 GB budget, 3.6 GB of it its own resources and about 680 MB other objects it does not track, which grow from 380 MB at the menu.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | A development build logs the tile pool's use and the video memory budget every second while driving | | agent | pending |
| 2 | The owner drives free roam with it, to see the pool full while textures blur | | agent | pending |
| 3 | A fix spec for the owner's ack, from what that run shows | | agent | pending |

