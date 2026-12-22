---
name: shaders-and-pipelines
kind: doc
description: where the game's 1,619 shaders live, what dxcompiler.dll really does, how pipelines are built at startup and during play, and what a replaced shader needs, read on 0.10.1
updated: 2026-12-22
links: [docs/research/performance-leads-on-0-10-1.md, docs/ops/where-the-game-keeps-its-files.md]
author: ecstra
editor: ecstra
---

# Shaders and pipelines

Read from the 0.10.1 exe, stamp `0x6B1BDFE2`, and the game's files on 2026-12-16, with no launch. It corrects the earlier belief that the game compiles its shaders at run time.

## Where the shaders live

- 1,619 compiled shaders sit in the exe's `.rdata`, 36 MB in all. The package holds none, only an old `system\cfg\shader_filter_list.txt` from the first Assetto Corsa, and there is no HLSL source anywhere.
- Kunos' own are 562 on Shader Model 6.5, all with the entry point `main`, 379 pixel, 124 compute and 59 vertex. Their names include the volumetric cloud raymarch, fog light injection and scatter, GTAO with temporal denoise, the shadow map blur and screen space shadows. The car material shaders run up to 143 KB each.
- AMD FidelityFX brings 1,030 compute shaders, the same 515 built twice for Shader Model 6.2 and 6.6, with FidelityFX buffer names for reflections, upscaling, denoisers and ambient occlusion. Which of them run is unknown.
- The rest are 25 old Shader Model 4 and 5 shaders and 2 on 6.0.
- Every DXIL shader carries a nonzero validator hash, so all were signed when built.
- 252 of the 379 pixel shaders already use half precision (`min16float`), as do 132 of the FidelityFX set, against 2 of Kunos' 124 compute shaders.
- Vegetation entry names include `VSGrassInstanced`, `VSWindInstanced`, `VSImpostor` and `VSImpostorInstanced`. No mesh or amplification shader is among them.

## What dxcompiler.dll does

- The exe statically imports `dxcompiler.dll` 10.0.19041.685 and creates DXC objects in three small wrappers.
- The compile wrapper at RVA `0x20522a0` has no call, jump or pointer to it anywhere, so it is dead code.
- The live use is reflection, reading the resource layout of the embedded shaders, called 6 times from one function.
- That build is the 2020 Windows SDK compiler. It targets Shader Model 6.5 at most, has only the old compile interface and an assembler, and signs only with `dxil.dll`, which the game does not ship.
- So the game compiles no shaders at run time. The startup preload is the graphics driver building pipelines from the embedded DXIL.

## Pipelines

- `enable_pso_cache` is on by default. `pipeline.library` holds a count and eight byte pipeline keys with no driver data, 557 at a fresh start.
- Five launches on 2026-12-13 logged `PSO Cache: preload completed, 557 PSOs in cache (557 compiled)` after 14.7, 24.7, 25.4, 28.4 and 29.6 s with warm caches, 27 to 53 ms a pipeline. Epic puts a warm NVIDIA cache hit at a few milliseconds, so either the driver cache misses or something serial is slow.
- The file grew from 557 to 571 keys in one evening, so 14 pipelines were first built during play, roughly 50 ms each at the preload's rate.
- The game ships no Agility SDK, so Windows' own D3D12 runtime runs. It reported SDK version 616 on the reference machine.

## How 0.10.2 hands a shader to its pipeline

Read from the 0.10.2 exe, stamp `0x6B22C5E3`, on 2026-12-22, for the compute shader that picks what the main view draws.

- One function builds each compute pipeline from a description it fills piece by piece. At `0x21360B8` it loads the shader's length, 24,760 bytes, into `r8` and its place, RVA `0x3735C50`, into `rdx`, and calls `0x2077FC0` with the description in `rcx`. That call only notes the pointer and the length as the compute shader's part, with no copy and no look inside.
- The root signature comes from a table of the game's own, and the pipeline is made right after through `CreatePipelineState` at `0x206A7D0`. No name inside the shader is ever read there, so a replacement has to match the registers and the layouts alone.
- This runs each time a renderer is built, at startup and on every graphics change.
- The mod points that one call at a stub that loads its own shader's place and length and jumps on. `acevo-sys` holds the place per build as `culling_shader`, `acevo-hook` the stub as `shader_handover`, and `acevo-culling` the shader.

## What a replaced shader needs

- The runtime rejects an all zero validator hash. The hash is a published modified MD5 the mod can compute itself. Runtimes from 1.615 also accept a bypass value of all `0x01` bytes, which older Windows may lack. The check is the runtime's, not the driver's.
- The game's own compiler is older than the one Kunos built with, whose shaders carry data from DXC 1.8 or newer, and it cannot build Shader Model 6.6. Replacements are compiled offline with a current DXC and signed.
- Under Proton, vkd3d-proton gets a replacement as DXIL the same way it gets the game's own, and `VKD3D_SHADER_OVERRIDE` swaps a shader by hash for testing. Whether vkd3d-proton checks the hash is unknown, so replacements are signed everywhere.
- Shaders Kunos did not touch in an update likely keep their bytes, so a table of hashes often carries over. `acevo-tools` could find a patched shader again in a new exe by its IR.

## Sources

- The validator hash, microsoft.github.io/hlsl-specs/proposals/infra/inf-0004-validator-hashing and devblogs.microsoft.com/directx/open-sourcing-dxil-validator-hash/
- The 1.615 hash bypass, devblogs.microsoft.com/directx/agility-sdk-1-716-0-preview-1-615-retail-shader-hash-bypass/
- Epic on pipeline precaching, dev.epicgames.com/documentation/en-us/unreal-engine/pso-precaching-for-unreal-engine
- vkd3d-proton, github.com/HansKristian-Work/vkd3d-proton
