---
name: project
kind: rule
description: the project's own rules, which every agent loads as a system instruction
updated: 2026-12-04
links: []
author: ecstra
editor: ecstra
---

# Project rules

ACEvoPerf is a `dstorage.dll` proxy mod for Assetto Corsa EVO plus Python tools.

- Branches cut from main and merge back into it by fast forward on the owner's word, without a PR
  unless the owner asks for one. No version branch opens until the owner names the next version
  (DEC-026). A merged branch is deleted locally and on GitHub.
- Commit messages open with `added:`, `fixed:`, `improved:`, `updated:` or `removed:`.
- Besides the gate below, a change to the mod needs a game launch by the owner that writes an
  `acevo_perf.log` showing the changed behaviour. Tool changes run against the real package or
  settings file.
- Tooling: PowerShell for `build.ps1` and `release.ps1`, `py -3` for `tools/*.py` on the owner's
  machine, `python3` in Git Bash. The game folder is only ever the `ACEVO_GAME_DIR` environment
  variable or an explicit option, never a path written into code, scripts or docs.
- Installing is copying the zip payload into the game folder, never a script. The game must be
  closed before `dstorage.dll` can be replaced.
- Runtime output (`acevo_perf*.log`, `*.csv`, game logs) is never committed. Analysis sessions
  live in `logs/<session>/` inside the repo (gitignored) and are summarised into
  `.agents/docs/research/`.
- Source layout: headers under `include/acevo/<area>/`, sources under `src/<area>/`, one folder
  per concern, `src/dllmain.cpp` only wires them. Python tools in `tools/`, their data files in
  `tools/data/`.
- `README.md`, `CHANGELOG.md` and `dist/README.txt` are written for players who have never seen the
  code, in short plain lines without internals or measurements. Read
  `.agents/docs/ops/public-docs.md` before changing any of them.
- `CHANGELOG.md` at the root records every user visible change in the same commit, one line in the
  player's words, under the next version's heading marked `(unreleased)` until that version is cut.
- Areas used by the trackers: `streaming`, `render`, `ui`, `stability`, `engine-flags`,
  `foundation`, `tooling`, `release`, `docs`.

### Gates

```bash
powershell.exe -NoProfile -ExecutionPolicy Bypass -File ./build.ps1
```
