---
name: BUILD-009-one-structured-log-for-players-and-a-session-folder-for-development
kind: build-spec
description: every log line names its level and feature, a header and an exit summary say what ran, the last log is kept, and development files leave the game folder
updated: 2026-12-16
links: [todos/TODO-003-one-structured-log-for-players-and-a-session-folder-for-development.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/structured-log
born: 2026-12-16
done: 2026-12-16
---

## Goal

The mod's logging is designed rather than grown (TODO-003). A player build writes one `acevo_perf.log` that names the build, the machine's GPU and budget, and what each feature did, every line saying which feature wrote it, and a development build keeps its own files out of the game folder.

## Behaviour

- Every line reads `[HH:MM:SS.mmm] <level> [<feature>] <message>`, the level `info`, `warning` or `error`, the feature the crate's own short name, such as `[tile-wait]`, `[dstorage]` or `[diag]`. Each crate logs through `acevo-core` under its name, as `log::info(TILE_WAIT, ...)` or a feature handle with `info`, `warning` and `error`.
- The log opens with a header before any feature line: the mod's version and the commit it was built from, the game build and its exe stamp, the system, the GPU's name, its driver version and the video memory budget DXGI reports, and one line per feature saying it came on or stood down and why.
- On Windows the system line is Windows' version and build. Under Proton or Wine, told apart at startup by ntdll's `wine_get_version` export as DEC-006 says, it is the Wine version and the host system Wine reports, such as `Linux 6.12`, and the Windows version Wine pretends to be is left out, since it says nothing about the machine.
- Under Proton the GPU lines say they come through Proton's translation of DXGI, and the budget is marked as not trusted, since Proton reports the whole card as the budget, the reading that broke 0.4's budget rule for a Proton player. A feature that sizes by the budget logs that it stood down or what it used instead.
- Where the game quits cleanly, the log closes with a summary of what each feature did, such as how many stuck loads the tile wait cancelled and the longest the frame counter stood still. The summary is written once as the game calls its exit, `TerminateProcess` on itself or the C runtime's `exit` or `_exit`, through hooks on the exe's import slots for those calls, since the rules keep `DllMain` free of work.
- At each launch the last log moves to `acevo_perf.previous.log`, replacing the one before it, so a relaunch after a crash or a hang keeps the log the problem happened in.
- Nothing personal is logged. A line is scrubbed of the user's profile path, user name and computer name before it is written, each replaced by a placeholder such as `%USERPROFILE%`, and the mod never logs a Steam account. Under Proton the Linux home folder and user name are scrubbed too, in both the `/home/<name>` and the `Z:\home\<name>` spelling, read from the `HOME` and `USER` variables Wine passes through.
- A development build writes its CSVs, its exception lines and a copy of the log into a folder of its own per launch, `%LOCALAPPDATA%\ACEvoPerf\sessions\<YYYYmmdd-HHMMSS>\`, and reads its experiment file from `%LOCALAPPDATA%\ACEvoPerf\acevo_experiment.txt`. Nothing a development build writes goes into the game folder but `acevo_perf.log`, and no launch overwrites another's session folder.
- The memory and pool samples stay CSV files, four rows a second, out of the log.

## Edge cases

- A game folder that takes no new file leaves the mod running without a log, as now, and a move to the previous log that fails keeps both where they are and writes the new one over `acevo_perf.log`.
- A session folder that cannot be made sends the development files nowhere, with one line in the log saying so, and the game folder stays clean.
- A header item Windows or DXGI does not answer reads `unknown`, and the log goes on.
- A game that is killed or crashes leaves no summary, and the log ends where the last line was written.
- A message holding the profile path in another case, or with forward slashes, is scrubbed the same.
- Under Proton a development build's session folder lands in the game's Proton prefix, under `compatdata/<app id>/pfx/drive_c/users/steamuser/AppData/Local/ACEvoPerf/`, which the measuring doc names.
- Wine that does not answer `wine_get_host_version` gives a system line of the Wine version alone.

## Out of scope

- A log viewer, log levels a player can change, and any upload of logs.
- New diagnostics. The development build keeps the probes it has and only moves where their files go.

## Decisions

- No new outside crate. The format, the previous log and the scrub are a few dozen lines in `acevo-core`, and the header's Windows calls are safe wrappers in `acevo-hook`, as the unsafe rule says.
- The commit comes from a build script in the entry crate that asks `git rev-parse --short HEAD` and passes `unknown` where git is not there, so a build from a source zip still builds.
- The summary waits on the game's exit calls, since the process gives a DLL no other clean moment outside `DllMain`. Each hook points one import slot of the exe at the mod's function after checking the game build and that the slot holds the very function the DLL exports, the same checks every patch makes, and needs no offset.

## Proof

- `brain gates` green, with tests on the line format, the levels, the move to the previous log in a folder built by the test, the scrub with paths in each case and slash, the header built from fixed values, and the summary from fixed counts.
- The owner's launch of a player build shows the header, feature lines with their names, and the summary after a clean quit, with the previous log beside it. A launch of a development build leaves its session folder under `%LOCALAPPDATA%\ACEvoPerf\sessions\` and nothing in the game folder but `acevo_perf.log`.
- The Proton lines are proven by tests on a header built from fixed Wine answers and by the scrub tests on Linux paths. No launch under Proton is possible on the reference machine, so they ship as untested, as DEC-006 says.

## Changes

- 2026-12-16, the summary moved from the main window going away to the game's exit calls. The owner's first launch quit from the menu and left no summary, since the game tears down for about 300 ms after its quit request and then ends itself with `TerminateProcess` or the C runtime's exit, so no window closes while the mod can still see it. The owner chose hooks on the exit calls over dropping the summary. The exe imports `TerminateProcess`, `exit` and `_exit`, which the hooks cover.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The line format, the levels and the feature names in acevo-core, every crate moved onto them | | agent | done |
| 2 | The previous log and the scrub of personal paths | | agent | done |
| 3 | The header, its Windows, Wine, GPU and driver readings in acevo-hook and the commit from a build script | | agent | done |
| 4 | The summary when the main window goes | | agent | done |
| 5 | The development build's session folder and its experiment file under LOCALAPPDATA | | agent | done |
| 6 | The docs and the measuring steps brought up to the new places | | agent | done |
| 7 | The gates green | | agent | done |
| 8 | The owner's launches of a player build and a development build | | agent | done |

