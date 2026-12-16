---
name: BUILD-008-the-planted-bug-test-output-leaves-git
kind: build-spec
description: the committed cargo mutants output leaves the repository and git ignores it from now on
updated: 2026-12-16
links: []
author: ecstra
editor: ecstra
status: closed
branch: fix/committed-test-output
born: 2026-12-16
done: 2026-12-16
---

## Goal

The `cargo mutants` output committed by accident leaves the repository, and git ignores it from now on, so no run of the planted bug check puts a user's paths into the public repository again (BUG-005).

## Behaviour

- `mutants.out/` and `mutants.out.old/` are taken out of git and off the disk.
- `.gitignore` ignores both at the repository's root, under the project's own lines, so a run without `--output` leaves `git status` clean.

## Edge cases

- The gates pass `--output` to a folder outside the repository, so they never write either folder, and nothing in them changes.

## Out of scope

- Rewriting the history of `0.5` on GitHub to take the files out of the old commits. That changes a pushed branch, so it waits for the owner's call.

## Decisions

- Ignore the two names rather than every `mutants.out*`, since cargo mutants writes only those two.

## Proof

- `git ls-files mutants.out mutants.out.old` lists nothing, and a `cargo mutants` run in the root leaves `git status` clean.
- `brain gates` green.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | take the folders out and ignore them | BUG-005 | agent | done |
| 2 | The gates green | | agent | done |

