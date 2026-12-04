---
name: DEC-004-canonical-pools-off-by-default
kind: decision
description: force_canonical_pool_sizes shipped commented out, superseded by DEC-005
updated: 2026-12-04
links: [docs/systems/engine-flags.md, decisions/DEC-003-staging-buffer-128mb.md, decisions/DEC-005-fixed-pool-sizes-by-default.md]
date: 2026-09-05
area: streaming
status: superseded
superseded-by: DEC-005-fixed-pool-sizes-by-default
author: ecstra
editor: ecstra
---

## Decision

The engine flag `force_canonical_pool_sizes` stays commented out in `dist/acevo_perf.ini` with the
measured numbers next to it, which are 1433 MB texture tile pool and 1433 MB mesh pool, against about
1115 MB each from the dynamic path with the staging cap.

## Alternatives

- On by default: 320 MB more texture residency, but the engine no longer shrinks the pools when a
  full grid or a night race pushes VRAM to the budget, and the result would be paging stutter.

## Consequences

- Users on 6 GB cards can opt in after checking `vram_used_mb` against `vram_budget_mb` in the
  timeline during their heaviest session. The lap of 2026-09-05 peaked at 4592 of 5226 MB with the
  dynamic pools, which leaves room for the experiment in TODO-005.
