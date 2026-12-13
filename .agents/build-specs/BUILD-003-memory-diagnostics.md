---
name: BUILD-003-memory-diagnostics
kind: build-spec
description: a development build samples the game's video memory and the process's memory four times a second, lined up with PresentMon
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
status: closed
branch: feat/memory-diagnostics
born: 2026-12-13
done: 2026-12-13
---

## Goal

A development build of the mod records the game's video memory and the process's memory four times a second while the owner drives, stamped with the performance counter PresentMon also uses, so a free roam run can be read frame by frame against memory. A player build carries none of it.

## Behaviour

- `cargo build -p acevo-dstorage --release --features diag` builds the development DLL. Without the feature `acevo-diag` is not in the build and nothing samples.
- In a development build the mod's setup starts one sampler thread. Every 250 ms it appends a row to `acevo_diag.csv` in the game folder, which starts empty at each launch. A row holds the performance counter, the local time, the video memory the process uses on its GPU and the budget Windows gives it, the shared memory it uses, and the process's committed memory and working set, in MB.
- The GPU sampled is the hardware adapter on which the process uses the most video memory, picked once that use is above zero, and the log names it.
- Every 10 s the log gets one line with the video memory in use, the budget and the peak since the line before.
- `docs/ops/measuring.md` says how to run PresentMon beside the game so its frame times line up with the CSV by the performance counter.

## Edge cases

- Before the game creates its device no adapter shows any use, so rows start once one does.
- A software adapter is never picked.
- The CSV cannot be created. The sampler stops, the log says so, and the game runs on.
- A memory call fails during a run. The row leaves that value empty, and the log names the failure once.

## Out of scope

- Frame times inside the mod, which PresentMon gives.
- The DirectStorage request counts and the log of the game's DLSS calls, each a branch of its own.
- Any fix.

## Decisions

- DEC-003: diagnostics in their own crate, left out of player builds.
- Frame times come from PresentMon 2.5.1, Intel's signed tool, run beside the game, rather than from a `Present` hook in the mod. It measures without touching the game, and on 0.9.1 its numbers matched the C++ mod's own.
- DXGI is reached through a few hand written vtable entries in `acevo-sys`, resolved from `dxgi.dll` at run time, with no new crate, since the sampler needs five calls and `windows-sys` carries no DXGI. Whether the `windows` crate comes in is settled with the DirectStorage wrappers, which need COM objects of the mod's own.
- The sampler waits on a channel with a timeout between samples, which is also how its owner stops it, so it needs no sleep.

## Proof

- `brain gates` green.
- Unit tests for the row and summary formats, the adapter choice and the peak.
- `cargo tree -p acevo-dstorage` without and with `--features diag`, showing `acevo-diag` only in the second.
- The owner's launch with the development DLL through a track and free roam, then quit, with PresentMon running. The CSV holds four rows a second whose numbers agree with the game log's `QueryVideoMemoryInfo` lines at its loads, and PresentMon's file lines up with it.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Tests for the formats, the adapter choice and the peak, failing first | | agent | done |
| 2 | The DXGI and process memory bindings and their safe wrappers | | agent | done |
| 3 | The sampler thread and the entry crate's diag feature | | agent | done |
| 4 | The measuring doc and the gates green | | agent | done |
| 5 | The owner's launch with PresentMon beside it | | agent | done |

