---
name: performance-leads-on-0-10-1
kind: doc
description: ranked leads for frame rate and load times on 0.10.1, with the free roam baseline's Ultra view distances and the startup pipeline preload
updated: 2026-12-16
links: [docs/research/free-roam-baseline-2026-12-13.md, docs/research/game-0-10-changes.md]
author: ecstra
editor: ecstra
---

# Performance leads on 0.10.1

What a research pass on 2026-12-13 found worth chasing for frame rate, 1 percent lows and load times on 0.10.1, ranked. Each lead says how it was found, and none is proven by a launch yet.

## Two corrections

- The free roam baseline ran Custom view distances at Ultra values, trees 6000 m, objects 5000 m, vegetation 1000 m and overall 16000 m, with Ultra grass, clouds and volumetrics, ported from the owner's 0.9.1 settings. The patch notes say these distances cap each mesh's authored draw distance, and the Eifel trees are authored to 5000 m with far shadows, so that run drew forest out to 5 km.
- `enable_pso_cache` is on by default on 0.10.1, its help reading "Enable the pipeline manifest and the startup pso preload". `pipeline.library` is KSPL version 5, a count and 557 eight byte pipeline keys with no driver blobs, so every launch builds all of them up front, the driver turning the DXIL embedded in the exe into pipelines, as `docs/systems/shaders-and-pipelines.md` says.

## Ranked

1. Where free roam's extra 7 ms of GPU time goes. A development build loads Microsoft's `WinPixGpuCapturer.dll` before the game makes its device, so PIX can time one free roam frame against one Nürburgring frame. The `freeroam_fast_load` flag skips grass and tree instance sets, which gives vegetation's share, and High view distances against Ultra give the distance cap's share. View distance, grass and traffic are menu settings, so what they show becomes advice to players, not a fix.
2. The startup pipeline preload holds the menu at every launch. The game log's gap from `COHTML library initialized` to `Dx12Backend Initialize Descriptor Heaps` is 0.1 s with no manifest and 18.7 to 34.6 s with `PSO Cache: preloading`, and the 18:42 launch took 29.6 s for 557 pipelines. A read on 2026-12-16 found that the game compiles no shaders at run time, since the compile path in `dxcompiler.dll` is dead code and every shader is embedded in the exe, so the wait is the driver building pipelines, as `docs/systems/shaders-and-pipelines.md` says. A cache of the compiler's output would save nothing. Building the pipelines on worker threads while the menu shows is the lead now, in `docs/research/loading-and-stutter-leads.md`.
3. The player's car uploads after world streaming in free roam. `commitMeshes merged` to `done` took 1.4, 4.1, 5.2, 6.4 and 9.1 s in five Eifel loads against 0.7 to 1.0 s at the Nürburgring, the tail of the load. The DirectStorage proxy can log the queue depth and request mix in that window, and where the car's requests wait behind the world's, a high priority queue for them could save 1 to 8 s a free roam load. The 17:43 load that hung stopped inside this upload.
4. Memory pools shrink for the rest of a session on 6 GB cards. A settings change sizes them from what is free at that moment, 448 MB for meshes and 512 MB for textures, and they never grow back. A patch in the sizing code could keep the launch sizes unless the budget itself fell. The `vram_budget_mb` flag can reproduce it. The risk is overcommitting video memory where it really is short.
5. Textures blur at random in free roam with about 700 MB of video memory unused. The texture pool is 0.4 of what is left, 1118 MB, and Eifel streams from 27 GB of terrain textures. Logging tile requests through the proxy shows whether 0.9.1's streamer faults survive, the load and drop flip and shared textures at the lowest priority, before a larger free roam pool is tried. 0.10 claims its own fix for that churn.
6. Hidden free roam settings through the game's own override. `eifel.scene` names `content\tracks\common_assets\overrides\eifel.graphicsoverride`, which ships empty. That format carries LOD scales for shadows, cubemaps and mirrors, stable shadow cascades, cloud resolution and time slicing, and `disableCloudShadows`, none of them in the menu. A loose file served through the override layer could trade a little look for a few percent each, sized once lead 1 names the costly passes.
7. The DLSS preset on RTX 20 and 30 cards. The DLSS 4.5 models cost 20 percent or more on RTX 30 against DLSS 4 and nearly double DLSS's memory, since those cards lack FP8. The game ships DLSS 310.9.16 through Streamline. Logging the preset it asks for in `slDLSSSetOptions` says whether offering preset K on RTX 20 and 30 is worth it. The owner dropped this lead on 2026-12-16, since DLSS is always optional.
8. Renderer patches once lead 1 names a costly pass, such as a screen space shading rate image for foliage, which gave up to 14 percent of GPU time in Gears 5 with no visible change. The risk to the look and to stability is high. The engine turned out to have its own shading rate image, and `docs/research/replacing-render-steps.md` ranks the render steps worth replacing.

## The 0.10.1 flags

The exe has 245 flags against 216 on 0.9.0, 41 new and 12 gone. Release builds ignore flags on the command line.

| Flag | Type and default | What it does |
|---|---|---|
| `vram_budget_mb` | int, 0 | Overrides the video memory budget the engine sees |
| `potato` | bool, off | Simulates 8 cores, 6144 MB of video memory and a 24 GB commit limit |
| `simulatedcores`, `ram_limit_mb` | int, 0 | The parts of `potato`, one at a time |
| `dx12_direct_storage` | bool, on | Off reads files through buffered OS reads |
| `dx12_deferred_descriptor_commit` | bool, on | Defers streaming descriptor commits to the start of the frame |
| `freeroam_fast_load` | bool, off | Defers track colliders and skips vegetation |
| `traffic_max_total_cars` | int, 80 | The cap on live traffic cars |

No flag sets the streaming radius, LOD, shadows or culling.

## Eifel's content

- 24,851 files and 32 GB. `eifel.scene` is 51.6 MB and holds 1.41 million grass instances, 1.05 million of them one tundra grass mesh of 4,143 triangles at its finest LOD, drawn to 150 m with no shadows.
- `eifel.terrainnew` sets the terrain `lod_factor` to 3.0 with over 100 vegetation layers, spaced down to 0.10 m.

Sources are the 0.10.1 exe and content, the game's logs from 2026-12-12 and 2026-12-13, the 0.10 and 0.10.1 patch notes, simrace247.com, tomshardware.com, xda-developers.com, the OptiScaler repository and Microsoft's DirectX blog on Gears 5's variable rate shading.
