---
name: check-the-install-before-asking-for-a-launch
kind: memory
description: build.ps1 builds into dist and only -Install copies it into the game, so the installed dstorage.dll is checked against dist before the owner is asked to launch
updated: 2026-12-04
links: [reviews/2026-09-fix-review-cohtml-build-guard/ledger.md, docs/ops/build-and-release.md]
author: ecstra
editor: ecstra
type: project
---

`build.ps1` builds into `dist/`, and only `build.ps1 -Install` copies the result into the game folder. One
review batch was verified against a stale install, so the launch proved nothing, which a renamed log line
caught (`reviews/2026-09-fix-review-cohtml-build-guard/ledger.md`).

It matters because the owner launches the game and drives every run, so a launch on the wrong build costs
their time and can pass a change that never ran.

Apply it by comparing the hash of the game folder's `dstorage.dll` with `dist/dstorage.dll`, or by finding a
log line only the new build writes, before giving the owner the launch script.
