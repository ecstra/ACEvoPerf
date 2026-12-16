---
name: BUG-005-planted-bug-test-output-is-committed-and-names-the-user
kind: bug
description: cargo mutants output was committed to 0.5 and pushed, and its debug log names the Windows user in file paths
updated: 2026-12-16
links: []
author: ecstra
editor: ecstra
status: fixed
severity: bug
area: tooling
reported: 2026-12-16
---

## Problem

The folders `mutants.out/` and `mutants.out.old/` are in git on `0.5` and on GitHub, 186 files of a `cargo mutants` run. Its `debug.log` holds file paths under the Windows user's own folder, so the public repository names the user, against the project rule that no path the project keeps carries a user name.

## Evidence

- `git ls-files mutants.out mutants.out.old` lists 186 files on `0.5`.
- They came in with commit 840e4f4 on 2026-12-13, from a run of `cargo mutants` in the repository's root without `--output`, which writes `mutants.out/` there and moves the last one to `mutants.out.old/`.
- `.gitignore` names neither folder, so a `git add -A` took them.
- `mutants.out.old/debug.log` names the user's folder in the paths of the cargo registry and the temp copy cargo mutants builds in.

## Fix

The cause is a `cargo mutants` run in the root without `--output` and an ignore file that left its folders out. Commit 3a1dc20 on `fix/committed-test-output` takes both folders out of git and off the disk and adds `/mutants.out/` and `/mutants.out.old/` to `.gitignore`. On the owner's word `0.5`'s history was rewritten the same day to drop both folders from the 38 commits that held them, so no commit on `0.5` holds them now. GitHub may keep the old commits reachable by their old hashes until its own cleanup.

## Verification

`git ls-files mutants.out mutants.out.old` lists nothing on the branch, and `git check-ignore` names the new lines for both folders.
