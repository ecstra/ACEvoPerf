---
name: replacing-render-steps
kind: doc
description: which of the game's render steps a mod could replace or make cheaper, how it finds them with no markers, and what other games measured, from the 2026-12-16 research
updated: 2026-12-22
links: [docs/systems/shaders-and-pipelines.md, docs/research/free-roam-baseline-2026-12-13.md, docs/research/performance-leads-on-0-10-1.md]
author: ecstra
editor: ecstra
---

# Replacing render steps

From two research passes on 2026-12-16, with reads of the 0.10.1 exe and the 2026-12-13 PresentMon run and no launch. Every gain here is another game's or an estimate. The first timing of each step on ACE came on 2026-12-17, in `docs/research/free-roam-gpu-steps-2026-12-17.md`. It put the depth pre-pass and the main pass for solid objects at 5.2 ms of free roam's 7.5 ms gap, and all sun shadows at about 1 ms, so lead 1 below gains 0.7 ms at most and lead 4 and lead 5 come first.

## What the frame looks like

- Free roam is GPU bound at about 17 ms, about 6.6 ms more than a track, as `docs/research/free-roam-baseline-2026-12-13.md` says.
- Of 11,823 free roam frames, 432 ran over 25 ms. In those the GPU was busy 97 percent of the time and never waited, and they sit on a smooth tail from 20 to 30 ms. So the slow frames are heavy views, not stalls, and cheaper GPU work raises the 1 percent lows directly.
- Free roam also shows about 0.3 ms every other frame, and in one stretch about 1 ms every third frame, which a track does not. That is likely work the game spreads over frames.
- The engine already culls instances on the GPU, Hi-Z feeding `instancesIndirectCommandBuffer`. A frame capture on 2026-12-22 showed that cull letting most hidden objects through, so fixing it is a lead of its own, in `docs/research/free-roam-frame-capture-2026-12-22.md`.
- It has variable rate shading built in, with a `shadingRate` field per material from 1x1 to 4x4, a `disable_vrs` flag and a compute shader that builds a rate image from velocity. Its log reports tier 2 with 16 pixel tiles on the 3060.
- The game emits no PIX markers. The `WinPixEventRuntime.dll` in its folder is DirectStorage's.

## Finding a step from outside

- The exe names a command list per pass, two copies each, `ZPrepass static`, `csmWrite`, `csmRead`, `deferred shadow cmdlist`, `LBuffer Opaque`, `AO`, `volumetrics`, `virtualMirror` and `TextureFeedback`, and render targets such as `shadow_csm` and `main_velocity`.
- Whether those names reach `SetName` is unverified, since the only wide string found is `Dx12CommandPool::Commandlist`. One development launch with hooks on `SetName` and `ExecuteCommandLists` settles it. Timestamps between command lists then time each step with no PIX, and that measurement ranks everything below.
- Pipelines match by DXIL entry name, such as `PSShadowDepthAlphaInA`, since bytecode hashes change with every build.
- The camera matrices, jitter, near and far planes, depth and motion vectors reach Streamline through `slSetConstants` and `slSetTagForFrame`, an API that stays stable across game builds. Streamline's interposer wraps the D3D12 objects, so the mod's hooks sit below its wrappers.
- Instances are culled on the GPU, so a choice per object is a compute pass between the cull and the draw. Bindless descriptor spaces let the mod's pipelines reuse the game's root signature.
- Work goes in only between command lists, with each resource's state learned from the barriers the game records.
- Vtable hooks see vkd3d-proton's objects the same way, as ReShade shows on Linux.

## Ranked

1. **Sun shadows**, an estimated 1 to 3 ms in free roam.
   - The cascades have resolutions from 512 to 8192 per split and a far split only `castFarShadow` meshes reach. Each cascade gets its own GPU cull, `CSInstanceVisibilityInstanceCullForDirectionalShadowDepth`, and the game refits them every frame from a depth reduction. Tree casters are alpha tested and sway in the wind. Cars have their own vehicle and opponent shadow maps.
   - An `ESM Cache` pool, ESM upload, filter and mip shaders and `shadowCacheMapIndex` show some cached layer exists, with unknown coverage. It gets read before any new cache is built.
   - `stableShadowCascades` is off in the owner's settings, so every cascade moves each frame.
   - The move is to force stable cascades, and on frames where a far cascade moved less than a texel, skip its clear, zero its indirect draw count with a small compute pass and keep the matrix the deferred shadow pass reads. Quantizing the sun direction used for shadows removes the reason Fortnite gave up caching sun shadows.
   - Insomniac's scrolled cascades skipped about 70 percent of static casters. Cyberpunk redraws its distant shadows over several frames every few seconds. Fortnite dropped sun shadow caching since its sun moves and its trees sway.
   - Risk is frozen sway in cached cascades, shadows that step as the sun moves, and traffic cars that smear if they land in a cached map. It breaks when the cascade count, the constant buffer layout or the pipeline set changes.
   - Tree shadow LODs and far shadows can also be set through content, which survives exe updates, as `docs/research/lighter-content-through-the-package.md` says.
2. **Fewer raymarch steps in clouds and fog**, maybe 0.5 to 2 ms if those steps are large. A loop bound changes in the shader's IR, with a jitter per frame that the cloud TAA cleans up. Cloud cost follows step count, 128 ms at 128 steps against 2.3 ms at 8 on a GTX 1080, and a sixteenth of the steps looked about the same with a jittered start and TAA (Toft et al. 2016). The clouds already use tile classification, upscaling, TAA and time slicing over 16 frames, so part of the saving is already taken. Risk is banding or flicker in the sky.
3. **Lower rate inside heavy compute steps**, GTAO, fog light injection and deferred shadows, one value per 2x2 pixels in shared memory, filled out within the same pass. Variable rate compute cut the heaviest passes of the 2025 DOOM, The Dark Ages, by about 30 percent, 1 to 2 ms. It is a hand rewrite per shader, the most fragile lead, with shimmer on edges.
4. **Vegetation geometry**, an estimated 0.5 to 2 ms in views full of grass.
   - Fewer triangles first, through a decimated index buffer or a LOD picked in the indirect arguments.
   - Mesh shaders only if a capture shows vertex work dominating, since Nvidium's gain came from the GPU culling ACE already has, and NVIDIA warns they do not always win. vkd3d-proton has run D3D12 mesh shaders since 2.7, and AMD cards take a compatibility path, so a fallback stays.
   - Grass is already lean, as `docs/research/lighter-content-through-the-package.md` says.
   - Replacement geometry writes depth the way the game does, since static motion vectors seem rebuilt from depth (`ZPrepass static`, `CSVelocityAndDepthPacking`). That is an inference.
5. **The engine's own variable rate shading** on foliage, terrain and the tree billboards, through the per material field or per draw from the pipeline hook. Gears 5 gained 8 to 14 percent at 4K with tier 2, with diminishing returns at 1080p and below, so expect a few percent here. Alpha tested foliage lost detail in Gears Tactics. vkd3d-proton supports it through `VK_KHR_fragment_shading_rate`.
6. **FidelityFX quality values**, if those passes run. Reflection samples per quad and traversal limits are values the game passes in, so the mod can lower them with no shader edit.
7. **The volumetric fog grid**, perhaps 0.3 to 1 ms at Ultra. Making it smaller means resizing the game's own resources, which is hard from outside.
8. **Small or already economised.** AO is GTAO with denoise, contact shadows run at half resolution through AMD's denoiser, mirrors reproject between two renders and probes carry a faces per frame field. Only player and cockpit cubemaps turned up, so extra cars in multiplayer probably cost probes rather than cubemaps.

## Dropped

- Half precision or reordered maths. Ampere runs FP16 at the FP32 rate, 35.6 TFLOPS both on an RTX 3090 against 32.6 and 16.3 on a Turing Titan RTX, and NVIDIA warns the conversions can make it a loss there. Two thirds of the pixel shaders already use it. It gains about nothing on the reference card and up to roughly 10 percent of a maths bound pass on Turing or RDNA 2.
- Mesh shader grass as a first move, for the reason under lead 4.
- DLSS preset tuning, which the owner dropped on 2026-12-16 since DLSS is always optional.
- Injecting a shading rate image into the game's draws, since the engine has its own. OpenXR Toolkit's author calls that kind of guessing fragile, and vrperfkit users reported a 1 to 2 fps loss.
- Half resolution with upsampling, dynamic resolution, rescheduling async compute and rewriting ExecuteIndirect, which all need new render targets or passes across every step.

## Prior art

- Worked in D3D12. RenoDX rewrites shaders through ReShade's add-on API, matching by CRC32 and assembling edited IR with DXC. OpenXR Toolkit injects variable rate shading. OptiScaler swaps upscalers by catching the game's upscaler calls. ReShade's Generic Depth finds the depth buffer by heuristics. vkd3d-proton overrides a shader by hash as a debugging feature.
- Did not carry over. RTX Remix needs fixed function D3D9, Special K remasters passes only in D3D11 and OpenGL, 3DMigoto is D3D11 only, and Skyrim's Community Shaders hooks the engine's own shader selection in D3D11.

## Sources

- Insomniac's cascade scrolling, advances.realtimerendering.com/s2012/insomniac/Acton-CSM_Scrolling(Siggraph2012).pdf
- Cyberpunk's shadows, history.siggraph.org/wp-content/uploads/2022/06/2021-Talks-Dybisz_Shadows-Optimizations-in-Cyberpunk-2077.pdf
- Fortnite's virtual shadow maps, unrealengine.com/tech-blog/virtual-shadow-maps-in-fortnite-battle-royale-chapter-4
- Toft et al. 2016 on cloud raymarching, arxiv.org/pdf/1609.05344
- DOOM: The Dark Ages variable rate compute, developer.microsoft.com/games/articles/2026/04/variable-rate-compute-shaders-doom-the-dark-ages/
- Gears 5 and Gears Tactics variable rate shading, devblogs.microsoft.com/directx/gears-vrs-tier2/ and devblogs.microsoft.com/directx/gears-tactics-vrs/
- The variable rate shading spec, microsoft.github.io/DirectX-Specs/d3d/VariableRateShading.html, and Intel's velocity and luminance adaptive rates, intel.com/content/www/us/en/developer/articles/technical/velocity-luminance-adaptive-rasterization-vrs-tier.html
- Nvidium, modrinth.com/mod/nvidium, and NVIDIA on mesh shaders, developer.nvidia.com/blog/using-mesh-shaders-for-professional-graphics
- vkd3d-proton 2.7, github.com/HansKristian-Work/vkd3d-proton/releases/tag/v2.7
- Ampere's FP16 rate, images.nvidia.com/aem-dam/en-zz/Solutions/geforce/ampere/pdf/NVIDIA-ampere-GA102-GPU-Architecture-Whitepaper-V1.pdf, NVIDIA's shader advice, developer.nvidia.com/blog/advanced-api-performance-shaders, and GPUOpen on FP16, gpuopen.com/first-steps-implementing-fp16/
- FidelityFX reflection settings, gpuopen.com/manuals/fidelityfx_sdk/reference_documentation/structs/ffx_sssr_dispatch_description/
- Streamline, github.com/NVIDIAGameWorks/Streamline
- RenoDX, github.com/clshortfuse/renodx, and ReShade's add-on docs, crosire.github.io/reshade-docs
- RTX Remix compatibility, docs.omniverse.nvidia.com/kit/docs/rtx_remix/latest/docs/introduction/intro-compatibility.html
- OpenXR Toolkit's eye target report, community.khronos.org/t/problem-with-fixed-foveated-rendering-both-eyes-are-always-using-the-left-eye-ring/110805
