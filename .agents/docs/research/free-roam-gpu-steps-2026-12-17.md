---
name: free-roam-gpu-steps-2026-12-17
kind: doc
description: the GPU time of each render step on 0.10.2, the Nürburgring against free roam, from the first launch of the GPU timer, with the world's geometry passes holding most of the gap
updated: 2026-12-17
links: [docs/research/replacing-render-steps.md, docs/research/free-roam-baseline-2026-12-13.md, docs/ops/measuring.md]
author: ecstra
editor: ecstra
---

# Free roam GPU steps 2026-12-17

The first launch of the development build's GPU timer, on 0.10.2+release.122 with the owner's settings unchanged, on the reference machine. It drove the Nürburgring for about 3.6 minutes, then free roam at the Eifel for about 3 minutes through forest. The session lives in `logs/gpu-steps-1-20261217/`, which git ignores.

## The run

- The Nürburgring ran 20,507 frames at 92.9 fps on average, 38.9 fps for the 1 percent low and a median frame of 10.6 ms.
- Free roam ran 9,028 frames at 53.0 fps, 23.9 fps for the 1 percent low and a median frame of 18.4 ms.
- Both were GPU bound, the GPU busy median matching the median frame.
- The GPU sat at its thermal limit, 87 C, for most of both drives, and slowed to 1575 to 1747 MHz. That weighs on both stretches alike, so the comparison holds, but the absolute frame rates sit below a cool GPU's.

## What the timer saw

- The game names every command list it submits, so each step comes with its name, such as `ZPrepass dynamic #1` or `postProcessingUpdate #0`. Each step has two copies, `#0` and `#1`, which alternate between frames.
- Its heaviest steps are recorded in parallel as `drawcallChunk #<copy>.<n>` lists that follow the step they belong to in the submission, so a chunk counts toward the named list before it.
- The timed lists sum to 10.1 ms a frame on the Nürburgring and 17.6 ms in free roam, about 96 percent of the GPU busy time PresentMon measured. Everything ran on one direct queue. A DirectStorage compute queue was timed too and a DirectStorage copy queue passed through.
- The table comes from `acevo-tools steps`, which merges the two copies and gives each chunk to its step on its own queue since BUILD-012. A first reading by a script over `gpu_steps.csv` tracked the step across all queues at once, so about 0.4 ms a frame of the main pass's chunks in free roam went to `fastGpuBuffersBarriers` on the game's other direct queue. The numbers below are the command's.

## GPU ms a frame by part of the frame

| Part of the frame | Steps | Nürburgring | Free roam | Gap |
|---|---|---|---|---|
| Main scene, solid objects | `LBuffer Opaque` and its chunks | 2.99 | 5.85 | +2.86 |
| Depth pre-pass | `ZPrepass static`, `ZPrepass dynamic` and their chunks | 1.29 | 3.63 | +2.34 |
| Sun shadows | `csm 0cmdlist` to `csm 3cmdlist` and their chunks | 0.28 | 0.98 | +0.70 |
| Reflection probes | `reflectionProbe realtimeCubemap`, `convolutionCommandList` | 0.37 | 0.97 | +0.60 |
| Mirrors | `mirror LBuffer Opaque`, `mirror LBuffer Transparent`, `mirror reproject` | 0.42 | 0.74 | +0.32 |
| GPU culling | `instanceVisibilityBatch` | 0.19 | 0.45 | +0.26 |
| Transparent with order independence | `LBuffer OIT` | 0.01 | 0.31 | +0.30 |
| Texture feedback | `TextureFeedback` | 0.10 | 0.31 | +0.21 |
| UI | `gameUi` | 0.23 | 0.38 | +0.15 |
| Post processing | `postProcessingUpdate` | 2.10 | 1.72 | -0.38 |
| Fog and clouds | `volumetrics` | 0.90 | 0.92 | +0.02 |
| Ambient occlusion | `AO` | 0.17 | 0.18 | +0.01 |
| The whole frame | | 10.1 | 17.6 | +7.5 |

## What it means

- Drawing the world's geometry is where free roam's cost goes. The depth pre-pass and the main pass for solid objects hold 5.2 ms of the 7.5 ms gap and 9.5 ms of the free roam frame. That is where the forests, the grass and the terrain are drawn, so the content leads in `docs/research/lighter-content-through-the-package.md` and the engine's own variable rate shading move to the top.
- Sun shadows cost about 1 ms in free roam, so caching them saves 0.7 ms at most, well under the 1 to 3 ms that `docs/research/replacing-render-steps.md` estimated from other games.
- Post processing is the largest fixed step, about 2 ms on every track, and fog and clouds take 0.9 ms everywhere.
- Which of the trees, the grass and the terrain fills the two geometry passes is still open. A launch with the `freeroam_fast_load` flag, which skips grass and tree instance sets, or with the game's own vegetation settings lowered, would split it.
