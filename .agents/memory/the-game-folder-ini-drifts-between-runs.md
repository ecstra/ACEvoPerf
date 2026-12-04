---
name: the-game-folder-ini-drifts-between-runs
kind: memory
description: the acevo_perf.ini in the game folder holds whatever the last run needed, so it is diffed against the ini the run should have before every launch
updated: 2026-12-04
links: [docs/ops/telemetry.md]
author: ecstra
editor: ecstra
type: project
---

The `acevo_perf.ini` in the game folder holds whatever the last run set, a developer switch or a test value
left behind. Runs in September 2026 had to be checked for exactly that, and release 0.3.1 and a branch build
of that month read the same switches from different sections.

It matters because a leftover switch changes what a run measures, and the memory census left on once froze
a race start for seconds.

Apply it by diffing the game folder's ini against `dist/acevo_perf.ini`, or against the ini saved with the
run, before every launch, and by setting every developer switch back to 0 after a run.
