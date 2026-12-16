---
name: TODO-003-one-structured-log-for-players-and-a-session-folder-for-development
kind: todo
description: every line names its feature and level, a header and an exit summary say what ran, old logs are kept, and development files leave the game folder
updated: 2026-12-16
links: []
author: ecstra
editor: ecstra
status: done
by: agent
area: logging
born: 2026-12-13
done: 2026-12-16
---

## What

The mod's logging, designed rather than grown. The owner agreed the shape on 2026-12-13, for the session after 0.5 is up on its branch.

## Shape

- A player build writes one log, `acevo_perf.log` in the game folder, where players find it.
- Every line carries the time, a level of info, warning or error, and the feature or crate that wrote it, such as `[tile-wait]` or `[dstorage]`, so a log points at the part that misbehaved. Each crate logs through `acevo-core` under its own name.
- The log opens with a header of the mod's version and commit, the game build, Windows' version, the GPU with its driver and video memory budget, and each feature with whether it came on or stood down and why.
- It closes, where the game exits cleanly, with what each feature did, such as how many stuck loads the tile wait cancelled.
- The last two or three logs are kept beside it, so a relaunch keeps the one a problem happened in.
- Nothing personal is ever logged, no user path, Steam account or computer name, and a test holds it.
- A development build writes its CSVs, its exception log and a copy of the log into a folder of its own per launch under `%LOCALAPPDATA%\ACEvoPerf\sessions\`, never into the game folder, and reads its experiment file from `%LOCALAPPDATA%\ACEvoPerf\`. Nothing there is overwritten by the next launch.
- The memory and pool samples stay CSV files, four rows a second, out of the log.
- A player may attach `acevo_perf.log` to a report, and the owner asks for log files when they are needed.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | A build spec for the owner's ack | | agent | done |
| 2 | The logger in acevo-core and every crate moved onto it | | agent | done |
| 3 | The development build's session folder | | agent | done |

## Done when

A player's `acevo_perf.log` names the build, the machine's GPU and budget, and each feature's state and doings, and a development launch leaves nothing in the game folder but that log.

Done on 2026-12-16 with BUILD-009 on `feat/structured-log`, 92be073 to 5ca7bd0. The owner's launches that day showed it. A player build's log opened with the version, commit, game build, Windows 11 and both GPUs with their drivers and budgets, every line named its part, and the log ended with the summary at a menu quit. A development build's files went to its session folder under `%LOCALAPPDATA%\ACEvoPerf\sessions\`, with only the log and the previous one in the game folder.
