---
name: TODO-028-clear-the-project-s-folders-down-to-what-is-needed
kind: todo
description: once the project is done, recordings, captures, builds and scratch files go, and only what a release or a doc needs stays
updated: 2026-12-25
links: [docs/ops/measuring.md]
author: ecstra
editor: ecstra
status: open
by: owner
area: release
born: 2026-12-25
---

## What

The owner on 2026-12-25 at 22:48. "We can clear out everything and keep only whats needed properly once the project is done." On that evening 120 GB of doubles and old runs went, and 29 GB of scratch files and mutation leftovers.

- `logs/`, where every session, capture, bench frame, lab frame and test build lies. The largest left is `verify-3-old-20261222/jam.dmp`, 14 GB.
- The mod's folder under `%LOCALAPPDATA%\ACEvoPerf\sessions`, and the scratch folders in temp.
- `target/`, and the game folder, which goes back to the released mod or to none.

## Done when

The owner has seen a list with sizes, said what stays, and the rest is gone.
