---
name: tried-and-dropped
kind: doc
description: one line each for what the C++ mod tried on 0.9.1 and dropped or proved useless, and why
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
---

# Tried and dropped

Everything here was tried on 0.9.1, a few on 0.9.0, so each verdict needs rechecking on 0.10 before it
rules anything out.

- Frame latency 1: the game sets its own latency of 2 right after creating the swap chain, and forcing 1 halved the frame rate on a GPU bound machine. Latency 3 sat inside noise.
- Tile queue at realtime priority: no measurable difference.
- Own DirectStorage core loaded as `dstoragecore.dll`: the game already owns that name, so it silently ran the game's 1.2.3.
- A newer `dstorage.dll` forwarder alone: it runs whatever core is loaded with no error, a silent no op.
- Bundled DirectStorage 1.3.0: worked, with no measurable change in throughput or hitches, since only one of its fixes touches this game.
- Merging texture requests into multi subresource requests: zero of 32,201 could merge, since requests interleave resources and their source buffers are separate allocations.
- Batching through `IDStorageQueue3::EnqueueRequests`: the drive is about a second of a 13 s load, not worth owning request order.
- BypassIO off against on: it is live, and load time did not change.
- Tile upload dedupe: 27 percent fewer tile bytes, no measurable frame gain, and the mod had to own pool placement, where two wrong texture defects showed. Fixing the streamer's flip removed the cause instead.
- Correcting the streamer's feedback conversion: the shader reading stops at zero, so textures would stop sharpening.
- Refusing the reload instead of the drop in a flip: leaves the texture on the coarser of its two mips.
- A priority bonus for resident levels: weighed against the flip and not built, since the swing it had to beat was never measured. 0.10's patch notes describe one.
- Keeping textures across camera cuts while room allows: saved 13 MB at a 1024 MB pool and never kept the livery.
- Charging the coarsest level a drop keeps in admission: cut waiting tiles after a restart from 1,600 to 160 but looked blurrier overall.
- Ranking the player's car lower, or AI cars as cars, in a full pool: each only moves the blur somewhere else.
- The game's own 366 MB mesh budget: froze the Nürburgring mesh streamer and churned the Red Bull Ring, and no budget size removed the frame cost of the bigger one.
- Tile pool sized from the video memory budget: under Proton the reported budget is the whole card, which fits one player falling from 90 to 20 fps and another unable to start. Back to a table by card size.
- Experimental static level of detail: fixed pop in and halved the frame rate at every tier, since every tree drew LOD0.
- Longer LOD distances and a negative mip bias: moved the switch distances at a frame cost and pop in stayed. The game's Custom settings already offer it.
- `texture_tier0`: stopped tile streaming and left the car at low detail.
- `ui_force_resource_preloading`: preloaded 181 MB with no felt change.
- `no_gi`: 3.2 percent of frame time bought by dropping global illumination, not shippable.
- `gibake_probes_per_frame` and `log_pso_on_creation`: the first changes nothing and the second prints nothing in the release build.
- `enable_pso_cache`: 4 to 5 s off a warm load, nothing while driving, and wrong materials on several cards.
- Agility SDK through exports added to the running exe: worked and changed nothing, since the game stops at `ID3D12Device12`, which Windows already provides.
- Reflex added by the mod: the driver confirmed it working and the frame rate did not move on a GPU bound card at its thermal limit. Boost had nothing to do. 0.10 has Reflex built in.
- Forcing the DLSS render preset: the NVIDIA app overrides the preset for this game, so nothing the exe asks for survives.
- Chasing the DLSS picture slide: the game's motion vectors sometimes claim about 0.3 px of camera movement the frame does not have. Left to the game.
- The 1 percent low hunt, 19 instrumented laps: ruled out the swap chain, fences, tile mappings, clocks and the cross adapter present path. Slow frames were the render thread late with no hot spot.
- Heap levers against memory growth (`HeapCompact`, `HeapOptimizeResources`, a private segment heap, a replacement allocator, a working set trim): none touched the live growth, and a second heap crashes on a foreign free.
- Freeing finished sessions one connect later: would hold 50 to 200 MB through each load.
- UI engine levers (V8 flags, layout work on a mod thread, pausing model sync, fewer visibility loops, batched layout reads): transitions unchanged, since the frame waits for the whole UI job.
- UI script overhaul (controls rows built in slices, transforms for the focus box): no felt change, and it broke the controls list.
- One document kept alive for the in race pages: the stall stayed and it crashed once.
- Pruning dead stylesheet rules or turning complex selectors off: 43 KB of 708 KB was dead, and 88.6 percent of rules need complex selectors.
- Same name proxies for `cohtml.WindowsDesktop.dll` or `v8.dll`: both are static imports mapped before the mod loads.
- The V8 sampling profiler through the inspector: crashes the game.
- Memory probes guarded by `__try`: each caught fault stalls the thread 120 to 210 ms in the game's crash logger.
- Flattening the incremental link thunk table: about 0.3 percent of render thread CPU, and it would turn 39.7 MB of clean pages into private commit.
- Free roam unlock on 0.9.0 through its password flag and a hidden panel: the package stopped at the Nürburgring complex. 0.10 ships free roam.
- Ghost car flag: records, saves and loads a ghost lap, and nothing in the exe draws it.
- Reproducing a crash on joining with custom tracks installed: dropped with no custom track on hand. The lead was a request larger than the staging cap, and 0.10 now caps at 128 MB itself and chunks large files.

Sources are the C++ mod's brain, its decisions DEC-003 to DEC-027, the wontfix bugs BUG-001, BUG-006,
BUG-036 and BUG-041, the dropped todos TODO-011, TODO-012 and TODO-030, the closed TODO-005 and
TODO-015, and the research docs under `docs/research/`.

