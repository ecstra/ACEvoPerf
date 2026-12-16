---
name: what-the-c-mod-learned-on-0-9-1
kind: doc
description: the C++ mod's findings on 0.9.0 and 0.9.1, topic by topic, with what 0.10 changed and whether each still applies
updated: 2026-12-16
links: [docs/research/game-0-10-changes.md, docs/research/tried-and-dropped.md, bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md]
author: ecstra
editor: ecstra
---

The C++ ACEvoPerf ran on the game's 0.9.0 and 0.9.1 from 2026-09-05 to mid October 2026. Its notes leave the working tree and stay in the ACEvoPerf repository's history. This keeps what is still worth knowing on 0.10, topic by topic. Each topic says what was found on 0.9.1 and how, what was tried and dropped and why, what 0.10 changed, and a verdict of still applies, no longer applies or unknown until measured.

The old notes numbered their bugs and decisions in a series that clashes with this repository's, so findings here are named by what they are. Nearly everything was measured on one machine, the RTX 3060 Laptop 6 GB at 1080p with a 5226 MB video memory budget, which presented through its integrated GPU until 2026-10-16 and throttles within two minutes of driving.

## In short

- **Still applies:** the DirectStorage forwarder and core split, a queue accepting only its declared source type, the drive never being what limits a load, the tile pool as one heap made at startup, the canonical pool flag costing frame rate, the flag scan and the harmful flags, the budget under Proton being the whole card, integrated GPUs reading as a card the size of their carve out, the stall a handled fault costs, and the measuring rules.
- **No longer applies:** the 1024 MB staging buffer and the crashes and missing icons it caused, the pools shrinking at every scene transition in 0.9.0's form, the blurry trackside screens, the pipeline cache handing back stale compiled blobs, and every patch tied to 0.9.1's build.
- **Unknown until measured:** the texture streamer's flip and ranking faults, how bigger cards fare with a fixed 1 GB tile pool, the session leak, the UI costs, the width of the 1 percent lows, the DLSS preset and the smearing, and the serial chain at the end of a load.
- **Measured on 0.10.1 since:** DirectStorage's GPU decompression holds about 260 MB the game never uses, and the tile pool's size only helps where it leaves the budget room.

## Texture memory sizing

### What the game did on 0.9.x

- After its own allocations the engine took the remainder, the video memory budget less what was in use at that moment. It set the texture pool to 0.4 of it and the mesh budget to the larger of 256 MB and 0.4 of it, with no ceiling. The log line reads `[Tile Pool] remainder N MB -> texture pool M MB`.
- "In use" came from the engine's own budget report. Resource is what its D3D12 memory allocator handed out, overhead is the allocator's block bytes less that, and other objects is the rest of the process's use. Block bytes counted as in use, so mesh pool blocks still pinned from the last track shrank the next sizing.
- The sizing ran at every video settings apply. 0.9.0 applied settings at the menu, at the race load and at a restart, each time with the old scene still resident. On the 6 GB card the pool went from 1117 MB in the menu to 633 MB in a race and 526 MB after a restart, with a gigabyte of the budget unused. 0.9.1 ran it once per launch.
- The game asked DirectStorage for a 1024 MB staging buffer and the runtime kept two of them in video memory. Other objects then read 2343 MB and both pools came out near 400 MB. With 256 MB they came out at 1015 MB, and with 128 MB at about 1115 MB. Measured on 0.9.0 by changing only the staging size.
- Without the mod the game raced on pools of 366 to 405 MB and streamed almost no textures. That was the mushy road, tyre and ground texture players saw.

### What the old mod did

- It capped the staging buffer at 128 MB, covered under DirectStorage below.
- It wrote `tile_pool_mb`, which makes the engine create the tile pool at that size once at startup and skip its own sizing. It also wrote `force_canonical_pool_sizes`, which with `tile_pool_mb` set only fixes the mesh budget, at the Low `texturePoolSize` define of 1433 MB, a cap that fills on demand.
- The defines are 1433, 2048, 3072 and 6144 MB for Low to Ultra, and an unset `texturePoolSize` means Low. With the canonical flag on and `tile_pool_mb` unwritten the engine takes the whole define, 6144 MB at Ultra. So once the canonical flag was on, writing nothing was never the safe choice.
- The tile pool came from a table by the card's dedicated memory, the "0.3.2 table" of the old notes. 1024 MB under 7 GB, 1536 MB under 11 GB, 2048 MB under 15 GB and 3072 MB above. 0.4 added 256 MB under 3 GB and 512 MB under 5 GB. The staging buffer went 128, 192 and 256 MB on the 7 and 11 GB steps. Only the 6 GB row was ever measured. The rows above it copied that card's 600 MB margin.
- The engine made its tile pool 7 to 68 ms before it created its swap chain, the first place the adapter it renders on can be read. So the mod read the card off the game's first DXGI factory, took the adapter with the most dedicated memory, and only warned afterwards when the game rendered on another one.
- On the 6 GB card at Ultra that gave 4.55 to 4.61 GB in use of the 5226 MB budget while driving, and one second at 5222 MB during a race load.
- It cost about 6 percent of frame rate against no mod, 0.8 ms more GPU work a frame, all of it detail the game would otherwise have dropped. Most of that was the 1433 MB mesh budget, 2.10 of 2.72 fps parked, and the texture pool 0.62 fps.

### Sizing from the budget, shipped and taken back

- 0.4 sized the tile pool at each launch from the budget Windows granted the game, read with `QueryVideoMemoryInfo` off the game's own DXGI factory before its device existed (old DEC-025). The pool was the budget less a reserve of 4200 MB at 1920 by 1080 plus 150 bytes for each extra pixel of the main display, rounded down to 64 MB, at most 6144 MB and never below the table. Where Windows could not say, the budget was taken as 87 percent of dedicated memory, the reference card's share.
- It went to every player with only the 6 GB card measured, where it landed on the table's 1024 MB anyway. Within hours a Proton player with an RTX 3080 10 GB at 1440p fell from 90 to 100 fps to about 20 with a broken rear view mirror, and another player's game would no longer start.
- Proton's DXGI, from DXVK, reports the whole card as the budget with nothing held back for the desktop. The reserve was measured against Windows' 87 percent, so the rule gave that card about 5.5 GB of tiles where the table gave 1536 MB. Allocations then spilled to system memory and render targets failed under vkd3d-proton. That is a reading of DXVK's source, and it fits both reports.
- The rule went back behind an experimental switch, off by default, the same day (old DEC-027). A Linux build on the table fixed both symptoms for that player.
- Other risks it carried. A PC where the rule read the wrong adapter, with two cards or a large UMA carve out, could get up to 6144 MB of tiles on a card that cannot hold them. 8 to 10 GB cards on Windows got almost no margin in a heavy race.
- A pool that grows and shrinks during play was weighed and refused. The engine builds the tile pool once at startup, and a resize means rebuilding it and reloading every texture, a blur and a stall at the moment a heavier section starts.

### What players on bigger cards saw

- On the table, players with 12 GB and bigger cards saw video memory use and GPU load drop with the mod in, and some had the game hang. Raising `tile_pool_mb` by hand cured both. A 10 GB RTX 3080 given 5 GB by hand ran clean.
- An 8 GB player had to set 5120 MB by hand on 0.3.2 to stop hangs on the load screen after car changes. On 0.4's budget rule the same player ran smooth in a 26 car online lobby.
- A 5070 Ti 16 GB ran better on the budget rule than on the table.
- Hangs cured by a bigger tile pool fit the wait this repository found on 0.10.1, a texture load waiting for a tile slot that only frees as frames are drawn. That is a reading. No such hang was caught in a dump on 0.9.1.

### On 0.10

- 0.10 adopted the 128 MB staging buffer, so the starvation is gone. The texture pool is 0.8 x 0.5 of the remainder, the same 0.4 overall, with a 512 MB floor, a cap from the `texturePoolSize` define, 1433 MB at Low, and a 100 MB dead zone. On the 6 GB card the rule gives 1118 to 1158 MB with no mod, which the dead zone keeps from applying in most sessions, so the tile pool stays at 1024 MB.
- The patch notes add a residency policy that holds back allocations while loading, which with the staging buffer is meant to steady low video memory cards, and cut the video memory of GI, motion blur and vehicle lights.
- The tile pool stays one fixed 1 GB heap of 16,384 tiles of 64 KB on the 6 GB card. Free roam runs it full, blurs textures with about 700 MB of the budget unused, and hangs some exits.
- A settings change mid session sizes the pools again from what is free right then, and they never grow back, 512 MB of textures and a 448 MB mesh budget in one session. That is the 0.9.0 shrink in a new place.
- On 2026-12-13 the rewrite forced the tile pool to 1280 MB through `tile_pool_mb`. Free roam ran at 25.6 ms of GPU work a frame against 17 ms, with video memory at 93 to 95 percent of the budget and the blur still there, in two launches with the GPU holding its clock. With DirectStorage's GPU decompression disabled instead, the game's own rule gave 1222 MB to textures and to meshes, free roam kept about 690 MB of the budget free and ran at 17.4 ms, and two of three blurry spots came out sharp.
- The old mod's 0.4 on 0.10.1 still wrote its flags. The canonical flag forced a 1433 MB mesh budget, free roam logged 1263 frames over 33 ms in 9 minutes, 3.8 a second against 0.6 a second at the Nürburgring GP, and the frame rate was seen to halve.

### Verdict

- **No longer applies:** the 1024 MB staging buffer starving the pools, and the shrink at every scene transition in its 0.9.0 form.
- **Still applies:** the tile pool is made once at startup, so a size has to land before that. The canonical flag forces a mesh budget that costs frame rate, so it is never set. A sizing rule is not a default until cards above 6 GB and Proton have run it. The budget is the figure to read, never dedicated memory. The game's own sizing still shrinks for good after a settings change.
- **Measured on 0.10.1:** a bigger tile pool helps only while it leaves the budget room. Forced to 1280 MB it cost a third of the frame rate, and grown to 1222 MB into the memory GPU decompression held it cost nothing.
- **Unknown until measured:** what clears the rest of the free roam blur, how 8 GB and bigger cards fare with a fixed 1 GB tile pool on 0.10, and what the game's own rule does under Proton, where the budget is the whole card.

## The texture streamer and the tile pool

### How it worked on 0.9.1

- About every 1.017 s the streamer ran a pass, a kick, on one frame of demand. Every texture level got a 16 bit priority from a material distance table or from GPU feedback. Levels were admitted in priority order against the pool budget, stopping at the first that did not fit. There was no hysteresis.
- The player's car and driver ranked 60000 less 500 per level at any distance. Levels GPU feedback asked for ranked 25000 plus half the sample count, up to 40000. Everything else ranked 15000 falling to zero over 200 m. No material carried the vehicle category, so AI cars ranked like trackside props.
- A load started only if the gate had room, the free tiles less pending less a 1024 tile margin. A kick started at most 128 loads, and none if the Resource Manager had any unfinished job. Drops came after the same kick's loads, so they never made room for them.
- The feedback pass reads back at least two frames late. Its shaders only count pixels whose screen position is a multiple of 16 on both axes.
- A drop put its tiles on a first in first out free list two frames later with no unmap, so a reload always landed on new slots. Nothing in the game writes into a streamed texture except DirectStorage, shown with a write detector.
- The tile queue carried whole standard mips. The packed tail went through the file to memory queue.

### Faults found and what the old mod did

- **The flip:** 17 material shaders measure detail against the loaded level, and the kick read it as if against the full texture. A texture on the budget edge loaded and dropped the same level every two kicks, 12 to 22 MB/s of repeated tile reads while parked and about 4 percent of frame time. The old mod refused the drop of a texture seen flipping, guarded by the 1024 tile margin. Parked churn went to zero. While driving it reached a fifth to a quarter of the reload traffic.
- **The lowest rank:** a texture drawn by several objects kept the lowest of their priorities, so the player's livery ranked as an AI copy of the same car. The old mod kept the highest.
- **Whole steps:** a load started only when every level between the current and the admitted one fit at once, and a skipped try still counted against the 128. Big textures waited at their coarsest level, the livery for 72 kicks. The old mod loaded the levels that fit.
- **A full pool:** at 1024 MB on the 6 GB card the pool held 14,800 to 15,360 of 16,384 tiles in normal play, with about 120 loads turned away on every parked kick. In a 30 car race the player's car and driver held 487 MB at the top rank. Ranking the car lower gave the room to the track, and ranking AI cars as cars took it from the track. The owner left the sharing as the engine had it.
- **The double promise:** admission counted the coarsest level of every tracked texture as free, but a texture left out kept that level uncharged, so about 1,500 tiles were promised twice. Charging them cut waiting tiles after a restart from 1,600 to 160 and looked blurrier to the owner. Dropped.
- **Camera cuts:** a cut forced a pass that loaded for the new shot first and dropped the old one after. At 1024 MB the car dropped whole at each cut away and its livery took 1.2 to 2.3 s to come back sharp. Keeping textures across cuts while room allowed saved 13 MB.
- **After a load:** the scene shows before streaming has caught up, 600 MB of tiles in the first visible second, settling over about 4 s. The requests cannot exist earlier, since the feedback needs the scene drawn.
- **Writing on the road:** blocky partly from the art, a 1024 by 64 texture shown whole, and partly from the full pool at Ultra ranking streamed decals low.
- The old fixes rewrote five call sites in the exe, each pinned by hashed code regions, and stood down on any other build.

### Tried and dropped

- Correcting the feedback conversion. The shader's reading stops at zero, so textures would stop sharpening.
- Refusing the reload instead of the drop. It leaves the texture on the coarser level.
- A priority bonus for resident levels. Weighed and not built, since the swing it had to beat was never measured.
- A tile upload dedupe. 27 percent fewer tile bytes over a lap and no frame gain on a thermally pinned card. It needs the mod to own pool placement outright. Two corruption traps were found by hand, redirecting a tile to its old slot and stale slot ownership after a move, and two more by replay, keying tiles by resource pointer, which the engine reuses, and one slot map shared by two heaps.
- The tile queue at realtime priority. No measurable difference.
- Tier 2 variable rate shading at 4x4. No frames gained, and it starved the feedback the streamer runs on, so its apparent 3 to 4 percent was the churn going away while road markings went blocky.

### On 0.10

- The patch notes claim a streamer hysteresis fix, a resident tier priority bonus with a drop grace period, plus other streamer fixes. That is the bonus the old mod weighed and did not build.
- Free roam on plain 0.10.1 blurs textures at random with the tile pool full. On 0.10.1 freed slots return through three per frame lists picked by the frame counter.

### Verdict

- **Still applies:** the tile pool is one fixed heap, freed tiles come back only as frames advance, and nothing but DirectStorage writes streamed textures. Variable rate shading starves the feedback.
- **Unknown until measured:** whether the flip, the lowest rank, whole step loads and the double promise survive 0.10's changes. Logging requests on the tile queue through the DirectStorage wrapper while parked shows a flip as the same resource and level loaded about every two seconds.

## Meshes and level of detail

- The mesh streamer has no hysteresis. A mesh with no demand last frame drops to its coarsest tier at once.
- The drawn level is the coarser of the distance level and the finest loaded tier, so a bigger budget never draws finer than the distance rule asks. 80 to 87 percent of LOD0 triangles are under a pixel where LOD1 takes over. A 1433 MB budget simply let the authored detail load, at a GPU cost.
- A budget under what a scene asks for removes detail. 366 MB froze the Nürburgring mesh streamer and churned the Red Bull Ring with 1.6 to 2.2 GB of uploads a lap. No budget size removed the frame cost of the bigger one.
- `-log_info=meshStreamer` on the command line makes it log `tracked N, used N MB, budget N MB`. Its use peaked at 461 MB at the Red Bull Ring. It is the way to read the meshes' use on 0.10, not yet tried there.
- The menu never wrote `staticLevelOfDetail`, so it sat at Low for everyone. The experimental static LOD fixed pop in and halved the frame rate at every tier, since all 324 vegetation meshes read 0, 0, 0 in their static LOD fields and every tree drew LOD0.
- Grass fades in a dithered band by design, and trees get their shadows at the switch to the shadow casting level.
- **On 0.10:** stable LOD replaced static LOD, view distance caps apply per category in the cull, and free roam grass changed. The game's own rule gives the 6 GB card a 1118 to 1158 MB mesh budget.
- **Verdict:** the mesh budget being a frame rate cost still applies, shown again by the old mod on 0.10. The rest is unknown until measured.

## DirectStorage

### The runtime

- `dstorage.dll` is only a forwarder. It loads `dstoragecore.dll` from System32 first, then from the exe's folder, and tail jumps to its `...Core` exports. Nothing checks that the two match, so a mismatched pair returns `S_OK` and runs the old code. Only `DStorageSDKVersion` read back off the loaded core says what really runs.
- The exe names `dstoragecore.dll` itself and loads it about 3 s before it calls the proxy. A second core loaded later by full path under the same name silently hands back the game's copy. That shipped once, and only the version read back caught it.
- The old mod shipped DirectStorage 1.3.0 as `acevo_dstoragecore.dll` and called its core exports directly. It worked, with no measurable change in throughput or hitches. One 1.3 fix touches this game, `DSTORAGE_DESTINATION_TILES` for resources whose width and height differ. The file IO race and the decompression deadlock people cite were already fixed in 1.2.3. 1.4 was a preview with nothing for this game.
- **On 0.10:** 0.10.1 still ships 1.2.3, the forwarder at file version 1.2.2407.1501 and the core at 1.2.3, checked on 2026-12-13. This repository loads the game's own core and ships none.

### Queues and requests

- Three queues, all at capacity 8192 and normal priority. `FileToMemory Queue` has a file source and carries one whole package entry per request, deciphered on the CPU after. `GpuUpload Memory Queue` has a memory source and carries one subresource per request. `GpuUpload File Queue` has a file source and writes straight into reserved texture tiles.
- No request used compression, `compressed=0 gdeflate=0` on every queue. The game never called `DStorageSetConfiguration`.
- The package's table of contents never went through DirectStorage. The engine read it at startup with plain 4 KB file reads through the C runtime.
- The game never asked for `IDStorageQueue3`.

### The staging buffer

- 0.9.x called `SetStagingBufferSize(1024 MB)` once after creating the factory. The runtime kept two buffers of that size in video memory and two on the CPU side, per factory and device, so commit carried four times the size.
- The old mod capped it at 128 MB. That fixed vanishing menu icons, crashes at startup and crashes on a car or track change on a 6 GB card, all video memory exhaustion. The owner verified it and about twenty launches reached the menu.
- A request larger than the staging buffer fails. The largest stock requests were audio banks of up to about 96 MB, so 128 MB left room. A player's crash joining a session with custom tracks installed on 0.3.2 had this as its likeliest lead, and was never reproduced.
- **On 0.10:** the game logs `[DirectStorage] staging buffer 128 MB` itself, and its notes say it now chunks huge files. The fix is the game's own, shipped with no credit, which is why this repository writes up its findings with each release.

### Tried and dropped

- Merging texture requests into multi subresource requests. Zero of 32,201 could merge in one Nürburgring load. Requests interleave resources, 65 percent of the breaks, and consecutive mips of one texture sit in separate source allocations, 28 percent. Barriers never broke a run.
- Batching through `IDStorageQueue3::EnqueueRequests`. The drive is about a second of a 13 s load.
- Reading ahead in the proxy and serving requests from memory. A queue only accepts its declared source type, and the two that reach the drive are file source. The ceiling was about a second anyway. A page cache variant needs BypassIO off.
- BypassIO off against on. It is live, with the tile queue peaking at 601 against 391 MB/s, and load time did not change.

### Verdict

- **Still applies:** the forwarder and core facts, the queue source rule, the drive not limiting a load, BypassIO not mattering, and a request larger than the staging buffer failing.
- **No longer applies:** the staging cap as a fix of the mod's.
- **Measured on 0.10.1:** GPU decompression held about 260 MB of video memory, which disabling it through the proxy gave back with loads no slower, so the game's requests still use no compression.
- **Unknown until measured:** 0.10's request mix, and whether the player's car waits behind world streaming in free roam.

## Session loads

- A Nürburgring session load took 15 to 17.7 s on 0.9.1, three quarters of it in `Track resources streaming`. The drive did about 470 MB/s of a 3 GB/s NVMe with the CPU at 40 to 80 percent, so the load was not disk bound. Tens of thousands of requests averaging 30 KB and 5.8 KB set the pace.
- The engine boosts its loading pool from 2 to 11 workers, and all eleven contend on the fiber job queue's lock. About a quarter of a busy worker's time went to spinning. Patching the spin loop to read before it exchanges made it worse, 29.6 against 24.9 percent spinning and the load 0.4 s slower. How the workers wait only moves time between spinning and blocking.
- The XOR decipher, about 4 GB per load, was not the cost.
- The tail of a load was a serial chain after streaming, the dynamic track preset parse, then car physics, then car graphics, ending 2.05 s after streaming. The Nürburgring preset is 63 MB, and 86 percent of it is an uncompressed terrain altitude grid of 8 million seven byte protobuf submessages, while the rubber state is a 16 MB zlib blob that inflates in 45 ms. The same parse froze the game 1.3 to 1.5 s at every return to the pits. Emptying the grid through the override layer was estimated at 1.0 to 1.4 s and never tried, since nobody traced whether the engine bounds checks it.
- The engine read 3.5 GB of package data a second time in one session, 633 MB of it inside one Nürburgring load, the same with the mod passive. The biggest repeats were `sfx/free_roam.bank` at 289 MB, track scenes at about 100 MB each and car meshes.
- A menu load carries the previous track's teardown, 1.46 s after a Nürburgring against 0.20 s after a Red Bull Ring.
- **On 0.10:** free roam loads in 22 to 31 s, with the physics scene 5 to 6 s, track streaming 15.6 s and the player's car upload landing last. The pipeline preload holds the menu 18.7 to 34.6 s at every launch.
- **Verdict:** unknown until measured. The job queue lock and the serial chain are where free roam load work would start looking.

## The pipeline cache and driver caches

- On 0.9.1 `enable_pso_cache` was off in the game. The old mod turned it on from 0.3.0 to 0.3.2, apart from three days. With it on the game wrote compiled pipelines to `pipeline.library` at exit, 26 to 31 MB, handed them back at later loads, and logged `PSO Cache: stale blob for Pipeline N (pipeline content changed), recompiling` for those it saw changed.
- Players then saw materials drawn wrong. Catch fences as glass in sunlight, trees unlit or white at night, a car's own main beam gone, pit fencing flashing every frame and cars glowing white. Reported on a 4090, a 4060 8 GB, a 4070 Ti and a 2070 8 GB, and seen once in weeks on the reference card. Every player who turned the flag off was cured. One player found a run with the file deleted clean and every run after it wrong. The best reading is a cached blob that passes the game's content check while built for other state. It was never caught in the act on the reference machine.
- A warm cache took 4 to 5 s off a load and one short stutter cluster off leaving the pits, and did nothing for frame rate or the 1 percent low while driving. The run that built the file paid about 5 s.
- `PSO Cache: N pipeline requests never completed, re-enabling them` appears at scene loads with the flag off too, so it is not the glitch.
- `log_pso_on_creation` prints nothing in a release build. `-log_debug=rendering` lists what the cache does.
- The NVIDIA driver's own cache serves repeat compiles across runs whatever the game does.
- **On 0.10:** the flag is on by default, its help reading "Enable the pipeline manifest and the startup pso preload". `pipeline.library` is now a manifest of 8 byte pipeline keys with no driver blobs, and every launch has the driver build them all up front from the DXIL embedded in the exe, as `docs/systems/shaders-and-pipelines.md` says.
- **Verdict:** the old glitch mechanism most likely no longer applies, since the file holds no blobs to hand back. Whether any material glitch came back on 0.10 is unknown. A shader cache of the mod's own must give bit identical output, be keyed by its whole input and the compiler's version, and be checked by eye on more than one card family, since the old glitches showed mostly on cards the owner does not have.

## DLSS

- On 0.9.1 the exe statically linked NVIDIA's NGX helper and shipped `nvngx_dlss.dll` 310.5. One function set every render preset hint from one value, 10 for one view and 13 for more than one, presets J and M in NGX's numbering. The shipped DLL only named presets A to E, so the hint was likely refused. The NVIDIA app overrides the DLSS preset for this game anyway, so nothing the exe or a mod asked for survived. Closed with no fix.
- The picture slide (old BUG-041). With DLSS on, the whole picture slid left and right now and then while the camera moved, worse in VR, where each eye shifted on its own. The jitter was a 14 step Halton (2, 3) sequence with the right sign, the create flags were 0x2B (HDR, low resolution motion vectors, inverted depth, sharpening, motion vectors not jittered) and the motion vector scale was 1. With the camera still the output was steady. Moving, a few frames in 18 carried motion vectors about 0.3 px off their neighbours with no such jump in the rendered image, and DLSS followed them. One frame claimed a full frame of camera movement it did not have. So the game's record of last frame's camera does not always match the camera it rendered. The game's own anti aliasing rejects history more readily, which fits the slide going away without DLSS. Left to the game.
- With DLSS selected on an integrated GPU where NGX is unavailable, the game drew at DLSS's input size in a corner of the screen, jitter on and nothing resolving it.
- Ultra Quality rendered 1443 by 812 for 1080p and Quality 1280 by 720.
- **On 0.10:** DLSS moved to Streamline 2.14.16 with DLSS 310.9.16 and DLSS 4.5. The patch notes fix a major source of ghosting, take wind out of the velocity pass and improve the chase camera. This repository still sees heavy smearing around the car in chase cam, its two antennas blended into what looks like one doubled antenna, gone with DLSS off, and the owner saw it on 0.9.1 too.
- **Verdict:** unknown until measured. Wrong motion vectors are the first suspect for the smear, as a reading only. Whether the NVIDIA app still overrides the preset under Streamline is unknown, so logging what the game asks for in `slDLSSSetOptions` comes before any preset work.

## Engine flags the old mod set

- The release build ignores `--name=value` on the command line. It reads a whitelist of 14 single dash switches, among them `-no_intro`, `-log_file=<path>`, `-log_info=<logger>` and `-log_debug=<logger>`.
- The old mod found each flag's storage by scanning `.text` for the `FlagRegisterer` constructor calls, then wrote values straight into it, at attach and again after the first DirectStorage factory. String flags were refused. The scan took 78 to 200 ms inside `DllMain` and survived 0.9.0, 0.9.1 and 0.10.1 unchanged, since names stay while addresses move.
- It shipped `no_intro`, `force_canonical_pool_sizes` and `tile_pool_mb` from the table, plus `enable_pso_cache` until 0.4.
- Never to enable, measured. `texture_tier0` stops tile streaming. `minimumcores` shrinks the render, physics and loading pools from 5, 6 and 2 workers to 2, 2 and 1.
- Not worth it, measured. `no_gi` saves 3.2 percent of frame time and 416 MB by dropping global illumination. `gibake_probes_per_frame` changes nothing. `ui_force_resource_preloading` preloads 181 MB with no felt change. `log_pso_on_creation` prints nothing.
- Never run, since they need a full grid. `ai_run_dynamic_track`, whose help text says it "may be a performance issue", and `car_update_complete_max_interval`.
- **On 0.10:** 245 flags against 216 on 0.9.0. With the old 0.4 installed the scan still found and wrote its flags, and the canonical flag's 1433 MB mesh budget came with a halved frame rate in free roam.
- **Verdict:** the scan method and the harmful list still apply, and the canonical flag is never set. The flags new in 0.10 are listed in the performance leads doc.

## Frame pacing, latency and Reflex

- The game calls `SetMaximumFrameLatency(2)` right after creating its waitable swap chain. Forcing 1 halved the frame rate on a GPU bound machine, 43 to 45 fps against 80 and more. 3 sat inside noise.
- Without Reflex the game's frames alternate long and short, with a correlation of minus 0.88 to the next frame parked. The old mod's Reflex evened that to one hump, a frame to frame swing of 1.5 to 1.9 ms against 2.6, and bought no frame rate on a thermally pinned card. The process priority, power throttling, timer and GPU priority tweaks changed at the same time and were never measured apart from it.
- What was left of the 1 percent low gap was width, p99 at 1.25 to 1.30 times the median. The game advanced and painted one UI view per frame in turn over the HUD and the car's displays, a 1 ms ripple on every third frame. Giving the HUD every frame lifted the 1 percent low by 7 fps at the same average at the Red Bull Ring GP, about 30 percent of the gap, for 0.02 ms a frame.
- `Present` returned a nearly fixed 2.5 to 4.4 ms after the previous frame's GPU end and carried half the slow frame excess. A desktop RTX 5070 with no integrated GPU showed the same gap, so presenting through the laptop's integrated GPU was not the cause.
- Instrumented laps ruled out fences, tile mappings, the swap chain queue, locks, the job scheduler, clocks, GI, the dynamic track and input polling. Slow frames were the render thread late with no hot spot.
- A window switch costs one stall as the pause page loads and another as the HUD reloads, 90 to 170 ms each. A device change once recreated all 21 DirectInput devices and restarted audio in 660 ms.
- A desktop at 60 Hz with vsync off held its 1 percent low at 60 fps, most likely frames rounding up to refresh steps when Windows composes them. The laptop never did. The game also caps an inactive window at 60 fps.
- An RTX 2070 on triple screens did about a tenth less GPU work per frame after toggling fullscreen and applying, for no logged reason.
- A VR player with OpenKneeboard had the game die of a stack overflow 3 s into the first menu. The mod's `Present` hook and OpenKneeboard's calling into each other is the leading reading.
- **On 0.10:** Reflex is built in, Off, On and On+Boost. The free roam baseline's 1 percent low is a broad band of frames near 31 ms.
- **Verdict:** unknown until measured. This repository takes frame times from PresentMon, which keeps it free of a `Present` hook of its own.

## Memory over a long session

- Every finished session, a practice or the menu, stayed in memory behind a reference cycle between its local server connection and its game mode, about 57 MB of live heap per Red Bull Ring visit with no levelling off. The old fix freed each finished session at the next connect on the game thread, one load late, and growth fell to about 5 MB a visit, never named.
- Commit grew 1.6 to 1.8 GB over three or four tracks. Its only cost found was page file space, not load time, blur or frame time.
- The video memory overhead spike after a track is the mesh streaming pool's 32 MB blocks pinned by menu buffers that load while the track is still being freed. The next load reuses them, so it is not a leak.
- Heap levers from a DLL, compaction, a private heap, a replacement allocator and a working set trim, touched none of the growth, and a second heap crashes on a foreign free.
- **On 0.10:** plain 0.10.1 no longer dies on reloads. Free roam holds about 4 GB more commit than a track.
- **Verdict:** unknown until measured, with the test that found it, seven identical visits and the live heap read in the settled menu after each. Free roam is a kind of session the old fix never saw.

## The UI

- Coherent Gameface, Cohtml 1.61.0.3 with V8, draws the menus, the HUD and the car displays. It makes no threads, and the frame waits for its whole job. Every page load read and parsed the 1.2 MB of stylesheets again. The game's generic `div:hover` and `div:focus` selector parts made one hover restyle 1,100 to 1,300 elements for 50 to 65 ms.
- In a session every menu ran at a third of the frame rate, from the view rotation above.
- The old mod's responsive UI fixed much of it by narrowing selectors, a style matching fix, keeping the menu view every frame and page script fixes. Kunos said the mod helped them with the UI.
- The V8 sampling profiler crashes the game. A script left running across a page change can jam the UI. The UI only advances while the window is active.
- **On 0.10:** the patch notes claim UI responsiveness and HUD hover stutter fixes. 0.10.1 still ships Cohtml 1.61.0.3.
- **Verdict:** unknown until measured.

## The package override layer

- The old mod served loose files from `<game folder>\acevo_mods\<package path>` in place of package entries, or as new ones, without writing the package. It hooked the file functions in every loaded module's import table and rewrote the table the game read at startup. A replaced slot got the loose file's size, a virtual offset past the package's end aligned to 64 KB, and its cipher bit cleared. Plain reads and DirectStorage requests at those offsets were then served from the loose file.
- It served two fixes generated from the player's own package. The trackside big screen flipbook, cooked with 3 of 12 mip levels and sized by its whole 8 by 8 sheet, got one header byte changed so it read as one level. The UI stylesheet got seven hover and focus selector parts narrowed.
- Only the 64 MB table was recognised, by its first slot hashing to its stored hash. 0.3.2 trusted one empty slot, which a repacked package could break. Paths over 223 bytes were skipped. Loose files stayed open for the life of the process. Table reads through overlapped handles, mapped views or modules loaded later were not seen. A whole decoded copy of the table cost 64 MB of commit for nothing, so later only the replaced slots were kept.
- One public multiplayer server accepted a join with served files. The online backend validates content SHA tables, so served content online is a risk that was never measured.
- **On 0.10:** the package is 98.2 GiB with the same 64 MB table, 151,838 of 262,144 slots used. The billboards are fixed natively. `eifel.scene` names `eifel.graphicsoverride`, which ships empty.
- **Verdict:** the format still applies. Whether 0.10 still reads its table with plain 4 KB reads at startup, which the layer relies on, is unknown.

## Integrated GPUs and hybrid laptops

- On an integrated GPU, DXGI's dedicated memory is a firmware carve out. The laptop's Radeon reported 496 MB. An AMD APU set to a fixed UMA size reports 2, 4 or 8 GB and reads as a card that size, and can outrank a smaller real card beside it.
- Windows grants an integrated GPU the PC's shared memory as its budget, 15,814 MB on that laptop. A budget rule sized a 6 GB pool out of the memory the game itself runs in, until the budget was capped at dedicated memory.
- `D3D12_FEATURE_DATA_ARCHITECTURE.UMA` tells the two apart but needs a device, and the pool was made before one was reachable.
- The game does not take Windows' default adapter. Its log names the adapter it uses, the discrete card on the laptop, while the monitor then hung off the integrated GPU.
- **Verdict:** still applies. This repository's sampler picks the adapter where the process actually uses the most video memory, which avoids ranking by dedicated memory, but only once the game has allocated.

## Proton and Linux

- The old mod worked under Proton as a plain `dstorage.dll`, with no launch option. One report came from Arch with GE-Proton11-7 and an RTX 3080. That player's own launch options were `VKD3D_CONFIG=force_raw_va_cbv PROTON_ENABLE_WAYLAND=1 gamemoderun %command%`, which the mod never asked for.
- DXVK's DXGI reports the whole card as the budget, with no share held back for the desktop, so any rule built on Windows' budget overfills a card under Proton. The 0.4 budget rule did, as above.
- Wine marks itself with the `wine_get_version` export of ntdll, which the old notes meant to use to skip a budget rule under Proton.
- **Verdict:** still applies to anything that reads the budget, the game's own 0.10 rule included, which is untested under Proton.

## 6 GB and 8 GB cards and player reports

- The reference card reports 5994 MB of dedicated memory and gets a 5226 MB budget at 1080p, 87 percent.
- Reported working on 0.3.x were an RTX 2060 6 GB twice, an RTX 3060 Ti, an RTX 3070 Ti, an RTX 3080 10 GB, an RTX 4050 6 GB laptop whose video memory overflow and stutter stopped, an RTX 4060 twice, one of them 8 GB at 1440p with DLSS Quality, a Radeon RX 6600, and Linux through Proton. On 0.4.0 an RTX 5070 Ti 16 GB, an RTX 4060 8 GB on triple 1080p screens and another 8 GB card.
- One player said the mod cured a freeze on every car change they had had since the game's 0.8, the shape the staging cap fixed.
- An RTX 4060 8 GB at Ultra on the table's 1536 MB tile pool ran 22,205 of its 24,576 tiles in use at Donington with no loads turned away.
- Unexplained reports were a Radeon player whose single player improved while multiplayer freezes stayed, and the VR stack overflow above.
- A thirty AI race start at the Nürburgring froze once on the reference card with video memory over budget, 5416 of 5226 MB, and did not come back in two later starts of the same grid.
- Reports are somebody's word and nothing here was tested on those cards. A list of faults is never read as a list of bad cards, and players are never asked to test builds or settings.

## Measuring

- The reference laptop's GPU reaches 87 °C within two minutes of driving and then throttles near 1500 MHz against a 1927 MHz peak. A pinned card turns saved GPU work into clocks rather than frames, which hid Reflex, variable rate shading and the dedupe. Pairs run back to back from a fixed parked view at the same temperature, since standing still the laptop lost 8.3 percent of its frame rate in 105 s.
- Until 2026-10-16 every frame went through the integrated GPU for display, so frame rates from either side of that date do not compare.
- On 2026-12-13, with the monitor on the RTX 3060, `nvidia-smi` logged once a second showed the GPU holding 1747 MHz at 64 to 86 °C with no power or thermal slowdown over drives of two to four minutes.
- PresentMon 2.5.1 agreed with the old mod's own frame times. A window not in focus shows as composed in PresentMon.
- The game's crash logger catches every first chance access violation, even one a handler then catches, and stalls the thread 120 to 210 ms writing a stack that names the proxy as `DSTORAGE.dll`. A mod never probes memory by faulting.
- Identical runs differ a lot in streaming traffic, 28 percent between two identical races, so a streaming change is judged inside one run or by replaying a recorded trace.
- The owner's eye against the release, with two restarts each, settled every visual question. Trace numbers alone got two of them wrong, the double promise fix and the glass fences first read as streaming.

The one line verdicts on everything else the old mod tried, the Agility SDK, static LOD, heap levers, UI engine levers, free roam on 0.9.0 and the ghost car among them, are in the tried and dropped doc.

Sources are the C++ mod's notes, README and CHANGELOG in the ACEvoPerf repository's history as of 2026-12-04, in particular its research docs on the texture streamer, the tile pool, DirectStorage 1.3, the pipeline cache, mesh level of detail, memory creep, mod cost and the optimisation deep dive, plus the 0.10 patch notes, this repository's own notes and a check of the 0.10.1 install on 2026-12-13.

