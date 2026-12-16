---
name: TODO-001-move-into-the-acevoperf-repository-on-the-0-5-branch
kind: todo
description: the rewrite replaces the C++ mod on a 0.5 version branch of the ACEvoPerf repository, with both histories kept, on the owner's go
updated: 2026-12-16
links: []
author: ecstra
editor: ecstra
status: done
by: agent
area: project
born: 2026-12-13
done: 2026-12-16
---

## What

The rewrite moves into the ACEvoPerf repository on GitHub as its next version, the way 0.4 was done. The owner set it on 2026-12-13, to happen when he gives the go.

## Agreed

- A version branch for 0.5 opens from `main`, all work collects in it, and feature branches are cut from it and merge back into it on the owner's word, deleted locally and on GitHub after. At release it merges into `main` with its tag. The old repository called its version branch `0.4`, so the name is the owner's pick of `0.5` or `0.5.0`.
- On that branch, one commit removes the C++ mod, its tools and its notes, all of which stay in the history and under the `v0.4` tags. A second joins this repository's history on, so every commit keeps its message and date.
- The old `sweep/agent-setup-upgrade` branch is deleted locally and on GitHub, since this brain already carries its fixes.
- The readme line the owner approved for `main` goes up with the move: "The game's 0.10 update includes the fixes from ACEvoPerf 0.4. A new ACEvoPerf for 0.10 is on the way, with more fixes, better performance and newer tech."
- The old folder's files that live only on this machine, its session logs, built DLLs, release zips and extracted game files, are deleted with the folder once nothing still uses them.
- This folder becomes the clone of the GitHub repository, and the project rule that keeps it local until the rewrite ships changes with the move.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | A history doc of what the C++ mod learned on 0.9.1, and a doc of where the game keeps its files, with no personal paths | | agent | done |
| 2 | The old tools still in use ported to Rust, so nothing reads from the old folder | | agent | done |
| 3 | The owner's go and the version branch's name | | agent | done |
| 4 | The move, the push and the rule change | | agent | done |

## Notes

- 2026-12-13, the move is done. `0.5` is on GitHub with both histories, the old branch is gone there, and `main` carries the readme line. What is left is the old folder, which waits for the tools crate's answers to match the Python tools (BUILD-007), then this folder's rename to `ACEvoPerf`.
- The mutants gate would diff from `main` and plant mutants in the whole workspace on a branch cut from `0.5`. On the owner's word on 2026-12-13 the local `main` was deleted and origin's default set to `0.5` on this clone, so the gate diffs from `origin/0.5`, as the project rule now says.

## Done when

The version branch is on GitHub with both histories, work continues there, and the old folder is gone.

Done on 2026-12-16. The move is cd333b0 and f5f1c90 on `0.5`, and the old folder was deleted once the tools crate, 548296a on `feat/tools-crate`, gave the same answers as its Python tools. Renaming this folder to `ACEvoPerf` waits for a moment no session runs in it.
