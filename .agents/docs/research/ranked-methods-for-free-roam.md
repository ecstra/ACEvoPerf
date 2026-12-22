---
name: ranked-methods-for-free-roam
kind: doc
description: every method found for making the free roam frame cheaper, ranked by what a replay of the owner's own frame measured first and by other games' numbers after, from the 2026-12-22 capture and two web searches
updated: 2026-12-22
links: [docs/research/free-roam-frame-capture-2026-12-22.md, docs/research/replacing-render-steps.md, docs/research/lighter-content-through-the-package.md]
author: ecstra
editor: ecstra
---

# Ranked methods for free roam

From the 2026-12-22 frame capture, its replay and two web searches the same day. The target is 80 fps, 12.5 ms a frame, from a median of 18.4 ms on 2026-12-17, so 5.9 ms have to go.

Three kinds of number stand here and they are kept apart. Measured means our replay of the owner's parked frame, on the reference machine and without DLSS. Elsewhere means a source measured it in another game or on another card. Estimate means neither.

## Measured on the owner's frame, and lossless

Medians of 12 to 14 frames each, the settings alternating in one run. The colours were compared in runs of their own, each started fresh from the capture. They differ from the game's by no more than two runs of the same settings do, and the depth image is the same on every pixel.

| Rank | Method | Replayed frame | Saved alone |
|---|---|---|---|
| | The game as it is | 18.55 ms | |
| 1 | An occlusion rule in metres on a finer depth level, and only the 22 terrain tiles that show in the two main passes | 15.09 ms | 3.46 ms |
| 3 | Corners shared in the depth pass, through an index buffer of its own, with its triangles reordered | 17.47 ms | 1.08 ms |
| 4 | Triangles reordered in both passes, nothing shared | 18.44 ms | 0.1 ms of the frame, 0.4 of the main pass |
| | All of these | 14.44 ms | 4.11 ms |

- Occlusion alone took 3.3 ms off the two passes and terrain alone 0.6 ms. They overlap.
- Changing only the game's 0.06 to 0.0005 took 1.4 to 1.6 ms off.
- After the occlusion fix the shared corners still save about 0.5 ms, and the reordering in the main pass 0.1 ms.
- On the Nürburgring frame, with no leaves before the camera and no such terrain, the occlusion rule took the replayed frame from 8.79 to 8.34 ms with the same depth image.

## Measured, with a limit

| Rank | Method | Result |
|---|---|---|
| 2 | Terrain left out of the shadows, the reflection probe, the texture feedback and the mirror | 1.6 ms saved alone, 1.5 on top of the others, 12.96 ms in all. This is the most it can give, since a few tiles do show in those passes and 2,147 pixels changed on screen |
| 5 | Smoke and dust shaded once per 4 by 4 pixels | 0.3 of 1.5 ms, and 23,264 pixels changed on screen. Not worth it as it is |

## Real heights for the terrain, measured

The two terrain rows above knew beforehand which tiles matter. This one does not, so it is what a mod can really reach.

- The terrain's vertex shader reads each height from the low 16 bits of an `R32_UINT` texture, in steps of 1/64 m, one texture of 4,352 by 4,352 texels with 8 levels per square of 2,048 m. The `splatmapsTable` of its `TerrainParams` buffer holds their places in the game's own descriptor heap.
- Each tile's instance names its square and its level, in the 16 bits other models use for density.
- The shader reads neither the instance's height nor its vertical scale, and the game writes all of the tiles' instances again every frame, in one copy of 18,432 bytes. So writing the real lowest height and the real range there gives the game's own culling a true box in every pass, and changes nothing that is drawn.

| Change | Replayed frame |
|---|---|
| The game as it is | 18.87 ms |
| Real terrain heights, nothing else | 18.24 ms |
| With the occlusion rule in metres, used on the terrain too | 14.81 ms |
| With shared corners and reordered triangles | 13.99 ms |

- The depth image is the same on every pixel. On screen 33 to 35 pixels of 1.17 million differ by more than 8 of 255 steps, against 17 between two runs of the same settings.
- The shadow and probe passes fall from 1.68 to 1.16 ms and the texture feedback from 0.91 to 0.70. The mirror barely moves.
- The main pass still keeps 137 of the 207 tiles where 22 show, so the rule for far terrain has room left.

## Not measured here yet

| Rank | Method | What it could give | Where the number comes from |
|---|---|---|---|
| 6 | Culling single triangles in compute after the depth pass, against this frame's own depth | 0.9 to 1.6 ms of the 3.1 ms the main pass still takes | Estimate from Activision, where the opaque pass fell 29 to 51 percent. DOOM Eternal drops about 70 percent of its triangles and saves up to 5 ms in dense scenes |
| 7 | Fog, clouds and probe filtering beside the depth pass on the compute queue | 0.7 to 1 ms | Estimate. NVIDIA measured 2.45 to 2.15 ms on an RTX 2080, and a bad pairing lost time |
| 8 | Reflection probe faces spread evenly over frames | About 0.5 ms and a steadier frame | Estimate from our timer. It overlaps with the terrain in the probe |
| 9 | Mirrors every other frame | About 0.4 ms | Estimate from their 0.8 ms. The settings file has `alternate_rendering`, and a setting a player can change is never shipped as a fix |
| 10 | Smoke at half resolution | Only in smoke, where the step passes 0.5 ms in 17 percent of frames | Elsewhere, 4.59 to 1.71 ms on a GTX 970 |
| 11 | Lighter models built on the player's machine | Unknown | Forza Motorsport 7 draws its 9 furthest cars as single draws. The parked cars mostly go with the occlusion fix, so the trees and grass near the camera are what is left |
| 12 | Texture feedback every fourth frame | About 0.15 ms | Estimate |

## Looked at and set aside

- Mesh shaders and one draw per cluster gain only below about one pixel per triangle, and one draw per cluster lost time on an RX 7600.
- A visibility buffer won 4.3 against 6.4 ms on an RTX 3070, but it means replacing every material shader.
- Coarser shading of the main pass has little to take, since its cost is vertices.
- Dropping the depth pass is out, since the main pass tests for equal depth.
- Empty draws, barriers and merged draws hold about 0.7 ms between them, and no source gained from cleaning them up.
- FP16, cached sun shadows, ambient occlusion and the driver level methods are too small here.

## What stands in the way

- It is one parked view with leaves before the camera. A drive has to confirm every number.
- The terrain fix has to keep each tile's height range up to date as the rings move and the height textures stream in. Twelve of 514 tiles held a texel of height zero in the capture, which may be ground not loaded yet.
- The occlusion test uses last frame's depth, as the game's does, so something moving away fast needs a wider margin. A second cull after the depth pass has no such risk for the main pass.
- The replay leaves DLSS out, so its frame is shorter than the real one by what DLSS takes.

## Sources

- Activision's geometry pipeline: https://www.activision.com/cdn/research/reac2021_geometry_pipeline_rendering_architecture_final.pptx
- DOOM Eternal: https://advances.realtimerendering.com/s2020/RenderingDoomEternal.pdf
- Granite's mesh rendering on an RTX 3070 and an RX 7600: https://themaister.net/blog/2024/01/17/modernizing-granites-mesh-rendering/
- NVIDIA on mesh shader culling: https://developer.nvidia.com/blog/using-mesh-shaders-for-professional-graphics
- Visibility buffer timings: http://filmicworlds.com/blog/visibility-buffer-rendering-with-material-graphs/
- Async compute on an RTX 2080: https://developer.download.nvidia.com/video/GDC-19/NSIGHT_GPU_TRACE_Bavoil.pdf
- Half resolution particles: https://therealmjp.github.io/posts/programmable-sample-points
- meshoptimizer's cluster speed: https://zeux.io/2025/09/30/billions-of-triangles-in-minutes/
- Forza Motorsport 7's proxies: https://simplygon.com/posts/5f1e97cd-b9e9-4746-b669-d6d6e893b662
- Skyrim Community Shaders' grass culling, done from outside a game: https://github.com/community-shaders/skyrim-community-shaders/pull/2614
