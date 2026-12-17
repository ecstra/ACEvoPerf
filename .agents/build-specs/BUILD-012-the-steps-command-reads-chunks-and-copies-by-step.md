---
name: BUILD-012-the-steps-command-reads-chunks-and-copies-by-step
kind: build-spec
description: acevo-tools steps counts each drawcallChunk list toward the step before it and merges each step's two copies, so a launch reads straight off by step
updated: 2026-12-17
links: [todos/TODO-008-the-steps-command-gives-each-chunk-to-its-step-and-merges-the-two-copies.md, docs/research/free-roam-gpu-steps-2026-12-17.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/steps-by-step
born: 2026-12-17
done: 2026-12-17
---

## Goal

The first GPU timing launch needed a script to read by step (TODO-008). The steps command does it itself, so every later launch reads straight off.

## Behaviour

- A step's copies merge into one step, the name with its copy mark taken off. A copy mark is a trailing `#<n>` with or without a space before it, a trailing `[<n>]`, or one trailing digit straight after a letter, so `postProcessingUpdate #1`, `volumetrics#0`, `convolutionCommandList1` and `renderState.beforeRenderUploadCommandLists[0]` read as `postProcessingUpdate`, `volumetrics`, `convolutionCommandList` and `renderState.beforeRenderUploadCommandLists`.
- A `drawcallChunk` list, with any `#<copy>.<n>` mark, counts toward the last list before it on the same queue that is no chunk, in the order the lists started on the GPU, so `LBuffer Opaque #1` and the chunks after it read as `LBuffer Opaque`.
- Everything else the command prints stays as it is, the stretches, the mean and 95th percentile a frame, and the steps that differ most.

## Edge cases

- A name whose last digits are no copy mark stays whole, such as `reflectionProbe realtimeCubemap 0,1`, `renderTargetOpen for backbuffer 0`, `csm 0cmdlist` and `unnamed list 3`.
- A chunk with no named list before it on its queue stays `drawcallChunk`.
- Lists on two queues never lend each other chunks.

## Out of scope

- Grouping steps into larger parts of the frame, such as all four shadow cascades into shadows, which stays a reading for the write-ups.

## Decisions

- The chunk's name, `drawcallChunk`, is the game's own, so the rule is written for it by name, as the steps command only ever reads this game's sessions.

## Proof

- `brain gates` green, with tests on the copy marks and the names that keep their digits, and on chunks given to the step before them on their own queue.
- On the first launch's session, `logs/gpu-steps-1-20261217`, the command prints `LBuffer Opaque` at 2.98 ms a frame on the Nürburgring and 5.49 in free roam, as `docs/research/free-roam-gpu-steps-2026-12-17.md` gives.

## Changes

- 2026-12-17, the command printed `LBuffer Opaque` at 2.99 and 5.85 ms a frame, not 2.98 and 5.49. The write-up's first numbers came from a script that tracked the step across all queues at once, which gave about 0.4 ms a frame of the main pass's chunks in free roam to `fastGpuBuffersBarriers` on the game's other direct queue. A chunk belongs to the step before it on its own queue, as this spec says, so the write-up now carries the command's numbers and every other row agrees within 0.04 ms.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The tests | | agent | done |
| 2 | The copy marks and the chunks in the steps command | | agent | done |
| 3 | The first launch's session read again | | agent | done |
| 4 | The gates green | | agent | done |

