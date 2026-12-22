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
- A visibility buffer for the whole scene won 4.3 against 6.4 ms on an RTX 3070, but it means replacing every material shader. One for the plants alone is a lead, under the second round below.
- Coarser shading of the main pass has little to take, since its cost is vertices.
- Dropping the depth pass is out, since the main pass tests for equal depth.
- Empty draws, barriers and merged draws hold about 0.7 ms between them, and no source gained from cleaning them up.
- FP16, cached sun shadows, ambient occlusion and the driver level methods are too small here.

## The second round, from the best games and the modders

Three more searches on 2026-12-22, over id Software, Valve, Guerrilla, Ubisoft and others, over Minecraft shader authors and modders, and over best practice for the first two fixes. Most famous gains outside cut pixel or CPU work, which does little for a frame held back by geometry. These are the leads that are new.

| Lead | What it could give | Where the number comes from |
|---|---|---|
| Corners shared in the main pass too, with the shading direction taken from each triangle's first corner | 0.5 ms at most, on top of every fix above | Measured in the replay for time only, 3.34 to 2.86 ms of main pass. It needs our own plant shaders, and it is lossless only if the wind leaves the direction equal across a triangle |
| A visibility buffer for the plants alone, so each visible plant pixel is shaded once in compute | About 1 ms of the main pass, overlapping the triangle culling | Estimate. Horizon Forbidden West saved 1.4 ms on PS5 at 4K with the same two passes as ours, and DOOM The Dark Ages went from 6.4 to 3.9 ms on Series X |
| Culling in two phases, what last frame's depth hides is tested again against this frame's | Safety first, then the margin can go | No margin with a finer depth level took the frame from 13.77 to 13.51 ms in the replay. Ubisoft paid 0.3 to 0.4 ms for the second phase on Xbox One |
| Shadow casters skipped where their shadow meets nothing visible | A few tenths of the 1 ms of sun shadows | Estimate. Assassin's Creed Unity dropped 30 to 80 percent of shadow triangles |
| Terrain split into smaller patches, with slopes that face away dropped | Part of the 137 tiles kept where 22 show | Far Cry 5 does all its terrain culling in about 0.1 ms. A finer depth level alone kept 120 |
| Longer cloud steps through empty air | 0.1 to 0.2 ms | Estimate. Skyrim Community Shaders went from 0.80 to 0.60 ms on an RX 9070 XT |
| Small objects dropped by their size on screen in shadows, probe and mirrors | Unknown, and it changes the picture | BeamNG does it, without numbers |

- The triangle culling at rank 6 may give less than its estimate, since back faces were the largest share elsewhere and leaves have two sides.
- DOOM Eternal and Horizon both keep their depth pass, and Ubisoft and Capcom build on occlusion first, which backs the order here.
- Valve plans for 10 of 11.1 ms and tunes the worst fifth of its views. For 80 fps that habit means aiming at about 11.3 ms.

## Pixel and shader work, the third round

There is little to win here, about 0.3 to 0.6 ms by the estimate of the search on 2026-12-22, against 4.8 ms from the geometry fixes.

- Shading the main pass once per 4 by 4 pixels in the replay took only 0.6 ms off it, with or without the geometry fixes. That is the least the lighting costs, since a tiny triangle is still shaded once. The two captures at different resolutions put it at 1.2 to 2.1 ms.
- In the capture post processing takes 0.65 ms with the DLSS call missing, the UI 0.60 ms, fog and clouds 1.06 ms, and ambient occlusion about 0.2 ms.

| Lead | What it could give | Where the number comes from |
|---|---|---|
| Asking the driver to keep its own shader optimisations, with `SetBackgroundProcessingMode` | Unknown, one call to try first | NVIDIA describes it, nobody gives a gain, and the vkd3d-proton source read does not implement it |
| Shaders built per material, with that material's constants folded in | 0.2 to 0.4 ms | Estimate. NVIDIA's own version of the idea gave 3.5 and 4.4 percent of frame rate on an RTX 2080. Of 71,000 branches in the 214 largest pixel shaders, about 27,000 depend only on the material |
| Fog cells behind solid ground skipped | 0.1 to 0.25 ms | Estimate. The game's shader has no depth input and lights all 3.4 million cells |
| The cloud shadow map every second frame | 0.05 ms | Estimate |
| Compute groups in strips for wide sampling passes | Under 0.1 ms | Estimate. NVIDIA took 47 percent off one denoiser on an RTX 2080 |

- Neural shaders, textures and materials help newer cards or save memory, and nothing found helps an RTX 3060's frame time today.
- The game's exe names a `shadowReceiverMask0` and `shadowReceiverMask1`, so skipping shadow casters nobody sees may be partly built in. That has to be checked before the lead above is worked on.
- No mod was found that measured a gain from swapping a game's pixel shaders for faster ones.

## Rules the plan for the first two fixes has to follow

- Draw when in doubt, and that covers boxes that touch the near plane, boxes too large for the coarsest depth level, boxes outside last frame's view, and the first frame after a load, a teleport, a camera cut or a new resolution.
- Test old depth with the old camera. The matrix the game gives its culling shader for this matches last frame's camera and not this frame's, so the same bindings are enough.
- A margin in metres covers depth alone. A camera that moves sideways uncovers things no margin protects, and a parked frame cannot show it, so wrong culls are counted while driving.
- Things that move get a box stretched by their movement, or are never culled on old depth. A car at 300 km/h moves 1.4 m a frame at 60 fps.
- Never cull a shadow caster for being hidden from the camera, and never use the main view's depth for the probe or the mirror.
- Terrain keeps its big box until its heights have loaded, and its range covers the shared edges.
- Match the game's shader by all of its bytes, keep the game's own as the way back, swap when it is bound, use the game's own root signature, and never touch the calls that load cached pipelines.
- Assume no wave size, and prove it on AMD and through Proton apart. Ship signed shaders, since Proton does not check the signature.
- Prove it with the depth equal on every pixel, the colours within what two unchanged runs differ by, and the worst part of the screen looked at by itself. Time it in alternating blocks.
- Test a forest crest, the Nürburgring, high speed, a fast look around, camera changes, a teleport, replays, photo mode, narrow views, the mirror and a low sun.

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
- Horizon Forbidden West's plants: https://d3d3g8mu99pzk9.cloudfront.net/JamesMcLaren/AdventuresWithDeferred_McLaren_James.pptx
- DOOM The Dark Ages: http://web.archive.org/web/20260725105153/https://static.graphicsprogrammingconference.com/public/2025/slides/visibility-buffer-and-deferred-rendering-in-doom/Lazarek-Hammer-visibility-buffer-and-deferred-rendering-in-doom-the-dark-ages.pdf
- Assassin's Creed Unity's two phases and shadow culling: https://advances.realtimerendering.com/s2015/aaltonenhaar_siggraph2015_combined_final_footer_220dpi.pdf
- Nanite's two phases: https://advances.realtimerendering.com/s2021/Karis_Nanite_SIGGRAPH_Advances_2021_final.pdf
- Far Cry 5's terrain: https://media.gdcvault.com/gdc2018/presentations/TerrainRenderingFarCry5.pdf
- CDLOD, terrain bounds by height range: https://aggrobird.com/files/cdlod_latest.pdf
- meshoptimizer, whose index buffers for first corner data suit the shared corners: https://github.com/zeux/meshoptimizer/blob/master/src/meshoptimizer.h
- Clouds in Skyrim Community Shaders: https://github.com/community-shaders/skyrim-community-shaders/pull/3357
- Valve on frame budgets: https://media.steampowered.com/apps/valve/2016/Alex_Vlachos_Advanced_VR_Rendering_Performance_GDC2016.pdf
- Swapping a shader when it is bound: https://reshade.me/forum/addons-discussion/8717-replace-shader-during-gameplay
- Wave operations: https://github.com/microsoft/DirectXShaderCompiler/wiki/Wave-Intrinsics
- Shaders built around zero values: https://arxiv.org/pdf/2011.10550
- The driver's background processing mode: https://microsoft.github.io/DirectX-Specs/d3d/BackgroundProcessing.html
- NVIDIA on that mode: https://developer.nvidia.com/blog/in-game-gpu-profiling-for-dx12-using-setbackgroundprocessingmode/
- Compute groups in strips: https://developer.nvidia.com/blog/optimizing-compute-shaders-for-l2-locality-using-thread-group-id-swizzling
- Fog cells skipped by depth, in Unity's source: https://github.com/Unity-Technologies/Graphics/blob/master/Packages/com.unity.render-pipelines.high-definition/Runtime/Lighting/VolumetricLighting/VolumetricLighting.compute
