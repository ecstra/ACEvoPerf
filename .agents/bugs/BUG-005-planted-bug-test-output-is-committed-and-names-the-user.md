---
name: BUG-005-planted-bug-test-output-is-committed-and-names-the-user
kind: bug
description: cargo mutants output was committed to 0.5 and pushed, and its debug log names the Windows user in file paths
updated: 2026-12-16
links: []
author: ecstra
editor: ecstra
status: open
severity: bug
area: tooling
reported: 2026-12-16
---

## Problem

The folders `mutants.out/` and `mutants.out.old/` are in git on `0.5` and on GitHub, 186 files of a `cargo mutants` run. Its `debug.log` holds file paths under the Windows user's own folder, so the public repository names the user, against the project rule that no path the project keeps carries a user name.

## Evidence

- `git ls-files mutants.out mutants.out.old` lists 186 files on `0.5`.
- They came in with commit 4474f27 on 2026-12-13, from a run of `cargo mutants` in the repository's root without `--output`, which writes `mutants.out/` there and moves the last one to `mutants.out.old/`.
- `.gitignore` names neither folder, so a `git add -A` took them.
- `mutants.out.old/debug.log` names the user's folder in the paths of the cargo registry and the temp copy cargo mutants builds in.
