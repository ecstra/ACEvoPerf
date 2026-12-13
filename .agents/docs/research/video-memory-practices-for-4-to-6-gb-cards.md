---
name: video-memory-practices-for-4-to-6-gb-cards
kind: doc
description: how engines and platform guidance manage video memory, streaming and pools, ranked for 0.10 on 4 to 6 GB cards
updated: 2026-12-13
links: [bugs/BUG-001-the-game-hangs-after-free-roam-with-its-resource-manager-spinning.md, bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md, docs/research/performance-leads-on-0-10-1.md]
author: ecstra
editor: ecstra
---

# Video memory practices for 4 to 6 GB cards

How well made engines and platform guidance handle video memory, texture streaming and pools, gathered on 2026-12-13 for making 0.10 work on 4 to 6 GB cards. Each line says where it comes from, and the fit to this game is marked as ours.

## Ranked for this game

1. **Pools that follow a smoothed budget and grow back.** Read the budget Windows gives the process, keep a rolling minimum over several seconds, aim at 80 to 90 percent of it or 256 to 512 MB under it, and resize the pools both ways with hysteresis. For this game it goes at the fixed 1 GB tile pool, the 700 MB left idle in free roam and the pools that only shrink after a settings change.
2. **Never block a loader on a pool slot.** Retire freed slots by the GPU fence that last used them rather than by frame count, and let a loader that finds the pool full defer or cancel rather than wait. For this game it breaks the hang in BUG-001.
3. **Even degradation under pressure.** One mip bias controller with high and low water marks gives up far terrain and vegetation first and protects the player's car and the road. Dropping a texture's top mip saves about 70 percent of its memory with little visible difference.
4. **One shared streaming budget** for textures, meshes and the tile pool, the tile pool growing in heap chunks. Large gain, deep engine work.
5. **DirectStorage hygiene.** Check whether GDeflate is used at all. Without it, up to twice the 128 MB staging buffer reserved for GPU decompression is waste, which DirectStorage 1.4's `CreateQueue1` avoids. With it, GPU decompression cost Ratchet & Clank 26 percent of its 1 percent low on an RTX 4080. Queues sized to twice the requests in flight, a high priority queue for visible misses, requests of 64 KB or more.
6. **Residency priorities.** High for render targets, depth and UAV heaps, low for streaming caches, in separate heaps, so where Windows demotes memory it takes the cache. Cheap, and only a hint.
7. **DLSS preset K on RTX 20 and 30.** NVIDIA's guide gives an RTX 3060 at 1080p 1.45 ms for preset K against 2.81 ms for M and 3.96 ms for L, the defaults for Performance and Ultra Performance. Those cards lack FP8.
8. **Upscaler mip bias** clamped to log2 of the render ratio, not one below it, for terrain and vegetation on small cards.
9. **Far terrain capped by distance.** The 27 GB terrain stream is the largest one.
10. **Render target budget.** Shadow, cubemap and mirror sizes by video memory tier. Frostbite's frame graph cut 147 MB to 80 MB at 720p through aliasing.
11. **Upload heaps in video memory**, `GPU_UPLOAD` or other CPU visible heaps, count against the budget and are worth a look.

The package with the most reach is 1, 2, 3 and 6, the memory used, no hang, even blur and the right things demoted. 5 and 7 are cheap side wins.

## Where it comes from

- Microsoft's residency guide and budget notification, learn.microsoft.com/en-us/windows/win32/direct3d12/residency, and `IDXGIAdapter3::RegisterVideoMemoryBudgetChangeNotificationEvent`.
- A Nixxes graphics programmer on budgets, rolling minimums and headroom, hvonck.com/blog/series/from-committed-to-demoted/fctd-12-advanced-budgets-and-demotion/
- Unreal's 90 percent budget target and its texture streaming safety pool, forums.unrealengine.com/t/dx12-vram-budget/2616586 and dev.epicgames.com/documentation/unreal-engine/texture-streaming-metrics-in-unreal-engine
- id Tech 5's non blocking virtual texturing, mrelusive.com/publications/presentations/2009_siggraph/05-JP_id_Tech_5_Challenges.pdf
- Titanfall 2's texture streaming, GDC 2017, Barb, Efficient Texture Streaming.
- Intel's Sampler Feedback Streaming sample, github.com/GameTechDev/SamplerFeedbackStreaming
- AMD on top mips and oversubscription, gpuopen.com/download/GDC2017-D3D12-And-Vulkan-Done-Right.pdf, and D3D12MA's residency advice, gpuopen-librariesandsdks.github.io/D3D12MemoryAllocator/html/optimal_allocation.html
- NVIDIA on staging buffers and GDeflate, developer.nvidia.com/blog/accelerating-load-times-for-directx-games-and-apps-with-gdeflate-for-directstorage/
- Ratchet & Clank's DirectStorage cost, tomshardware.com, the DirectStorage bug report on Ratchet & Clank.
- DLSS 4.5 preset costs, NVIDIA's DLSS programming guide, techspot.com/news/110835, digitalfoundry.net.
- The game's own patch notes, where 0.7 moved the streamer to GPU feedback, 0.8 made the pools resizable against a live budget, 0.10 changed the texture pool sizing on lower end cards and added a resident tier priority bonus and a drop grace period.

The full report with every source is `research/sources/video-memory-practices-report.txt`, with its raw notes beside it, kept as plain text since it is the research pass's own writing.
