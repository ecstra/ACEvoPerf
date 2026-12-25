---
name: building-the-culling-shader
kind: doc
description: how the mod's own culling shader is compiled, signed and tested after a change to its source
updated: 2026-12-26
links: [docs/systems/shaders-and-pipelines.md]
author: ecstra
editor: ecstra
---

# Building the culling shader

The mod's culling shader has its source in `crates/acevo-culling/src/culling.hlsl`. What ships is `culling.dxil` beside it, compiled and signed ahead, since a player's machine has no compiler to rely on. So the crate builds without one, and only a change to the source needs these steps.

## Compile it

The compiler is Microsoft's DirectX Shader Compiler, `dxc.exe` 1.8.2505.32, from the NuGet package Microsoft.Direct3D.DXC or its GitHub release. `dxil.dll` has to lie beside it, since that signs the shader and Direct3D refuses one without a signature. From `crates/acevo-culling/src` run

```powershell
dxc -T cs_6_5 -E main -O3 -Qstrip_debug -Fo culling.dxil culling.hlsl
```

Shader Model 6.5 is what the game's own shader uses, so ours asks nothing more of a card.

## Test it

- `cargo test -p acevo-culling` runs the compiled shader on the software graphics card every Windows has, so it needs no GPU and no game.
- One test holds the compiled file and its source together. After a change it fails and prints two lines, which go into `culling.digests` beside the shader.
- `cargo test -p acevo-culling -- --ignored` runs the shader and the game's own on the same 300 random worlds and takes about 15 s. It reads the game's shader out of the exe, so `ACEVO_GAME_DIR` has to name the game folder, and it knows the shader of 0.10.2 alone.

A test that passes at once proves little. Break the rule it stands for in a copy of the source, compile that, and see the test fail before trusting it.

## The check of single triangles

The check that leaves hidden triangles out of the main pass has one source, `crates/acevo-visible-triangles/src/check.hlsl`, with four entry points that ship as four files. The compiler is the one of Windows' SDK 10.0.26100.0, `dxc.exe` 1.9.2602.17, with its `dxil.dll` beside it. From `crates/acevo-visible-triangles/src` run

```powershell
dxc -T cs_6_5 -E levelMain -O3 -Qstrip_debug -Fo levels.dxil check.hlsl
```

```powershell
dxc -T cs_6_5 -E prepareMain -O3 -Qstrip_debug -Fo prepare.dxil check.hlsl
```

```powershell
dxc -T cs_6_5 -E checkMain -O3 -Qstrip_debug -Fo check.dxil check.hlsl
```

```powershell
dxc -T cs_6_5 -E settleMain -O3 -Qstrip_debug -Fo settle.dxil check.hlsl
```

- `cargo test -p acevo-visible-triangles` runs them on the software card with the mod's own lists and recording, `software_gpu::triangles`. Where Windows has its Graphics Tools, Direct3D's own checks watch every call and a wrong one fails the test.
- The lines of the digests go into `check.digests`.
- The root signature is in the source, and `card.rs` in `acevo-hook` names its parameters by number, so the two change together.

## What the software card is

`acevo-hook` holds it as `software_gpu`, behind a feature of the same name that only a crate's tests turn on. It makes a Direct3D 12 device on Windows' own software adapter, binds buffers and one texture, runs the shader and hands back what it wrote. A later shader of our own is tested the same way.
