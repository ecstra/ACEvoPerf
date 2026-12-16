---
name: engine-practices-for-open-world-frame-rate
kind: doc
description: what well regarded engines do for open world rendering, loading and frame pacing, ranked for 0.10 free roam on a 6 GB card
updated: 2026-12-16
links: [docs/research/video-memory-practices-for-4-to-6-gb-cards.md, docs/research/performance-leads-on-0-10-1.md]
author: ecstra
editor: ecstra
---

# Engine practices for open world frame rate

What well regarded engines do for open world rendering, loading and frame pacing, gathered on 2026-12-13 and ranked for free roam on a 6 GB RTX 3060. Every gain for this game is an estimate until a launch measures it.

## What 0.10 already does

The 0.10 patch notes list Hi-Z occlusion culling with grass in it, a foliage depth prepass with alpha to coverage, per category view distance caps applied in the cull, tweaked free roam grass, cheaper mirror and cubemap vegetation, a reworked DirectStorage staging buffer, a residency policy that defers allocation, and AMD FSR frame generation through ffx-api, which runs on RTX 30 cards. The leads below go after what is left.

## Ranked

0. **Measure first.** GPU timestamps the mod places around each command list batch and each run of draws sharing a pipeline and target, with a log of the CPU side streaming calls, show what fills free roam's extra 6 to 7 ms over a race track. It decides the order of 2, 4, 6 and 7.
1. **A free roam profile of the game's own settings**, applied when free roam loads and put back after it: vegetation, tree and object distances, shadow LOD, cloud resolution and time slicing, GI rate, the traffic cap. An estimated 1.5 to 4 ms, at the cost of more pop in. Forza Horizon's tuned settings ran 57 percent faster than its top preset on an RTX 3070, and Horizon Zero Dawn's clouds got ten times cheaper by updating a sixteenth of their pixels each frame. Whether a profile of menu settings counts as a fix is the owner's call.
2. **A cheaper tundra grass.** A simplified index buffer over the same 4,143 triangle mesh, thinned by distance, where the measurement shows grass costs. Ghost of Tsushima draws 83,000 blades of 7 to 15 vertices in 2.5 ms. A read of the package on 2026-12-16 found the tundra grass already lean, its full mesh drawn only within 3 m, cards from 35 m and density 0.2, so this lead has little room left, as `docs/research/lighter-content-through-the-package.md` says.
3. **A cache for the run time shader compiler.** Dropped on 2026-12-16. The game compiles no shaders at run time, since the compile path in `dxcompiler.dll` is dead code and every shader is embedded in the exe, so the startup preload is the driver building pipelines, as `docs/systems/shaders-and-pipelines.md` says. Building them on worker threads is the lead now, in `docs/research/loading-and-stutter-leads.md`.
4. **Cheaper far shadows.** Settings first, then updating the far cascades every second to fourth frame with their matrices held, as Crysis 2, Cyberpunk and CryEngine do. The game's stable cascades snap to whole texels, which makes that viable. An estimated 0.5 to 2 ms.
5. **DirectStorage set by the proxy itself**: staging buffer, queue capacity, threads, a high priority queue for the player's car, and GPU decompression off where it runs while driving. Removing DirectStorage lifted Ratchet & Clank's 1 percent low 26 percent and Spider-Man 2's 18 to 25 percent.
6. **The stalls behind the 1 percent lows**, 35 to 43 ms frames: tile mapping updates, fence waits, readbacks, pipeline and resource creation during play. NVIDIA advises tile mapping updates on a copy queue and no unmaps to a null heap.
7. **Cubemap and mirror updates spread over frames**, as the original Assetto Corsa's faces per frame setting did. An estimated 0.3 to 1.5 ms.
8. **Variable rate shading** on vegetation and terrain, small at a 720 to 1080p internal resolution.
9. **GPU upload heaps**, which need Resizable BAR and a newer Agility SDK, and cost video memory.
10. **Frame generation** is the game's own FSR frame generation, and DLSS stays on its K model on RTX 20 and 30 cards.

## Not for a mod

A GPU driven or mesh shader renderer, baked impostors for the far trees, run time virtual texturing of the terrain, work graphs, a rebuilt async compute schedule, and `ID3D12PipelineLibrary` on NVIDIA.

## Where it comes from

Guerrilla's GDC talks on Horizon Zero Dawn's GPU procedural placement and vegetation, Sucker Punch's Ghost of Tsushima grass talk, Remedy's Northlight mesh shader notes, Massive's Snowdrop, Ubisoft's Anvil and Dunia, Capcom's RE Engine shadow talk, Insomniac and Nixxes on the Spider-Man ports, Playground's ForzaTech settings data, Microsoft's DirectStorage guidance and Gears VRS posts, NVIDIA's D3D12 tiled resource advice, Intel's Sampler Feedback Streaming sample, and the vkd3d-proton project. The full report with every URL is `research/sources/engine-practices-report.txt`, with its raw notes beside it, kept as plain text since it is the research pass's own writing.
