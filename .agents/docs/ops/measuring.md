---
name: measuring
kind: doc
description: how to record a run with the development build and PresentMon so frame times and memory line up
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
---

# Measuring

How to record a run with the development build and PresentMon, so frame times and memory can be read side by side.

## The development build

- `cargo build -p acevo-dstorage --release --locked --features diag` builds `target/release/dstorage.dll` with the diagnostics in it. A player build leaves `--features diag` out and carries none of them.
- With the game closed, the game's own `dstorage.dll` is copied aside once, into `logs/stock-dstorage/`, and the development DLL is copied over it. Copying the stock file back undoes it.
- The DLL writes `acevo_perf.log` and `acevo_diag.csv` in the game folder, both fresh at each launch.

## acevo_diag.csv

- Four rows a second, from a thread of the mod's own.
- `counter` is the performance counter, the clock PresentMon stamps frames with.
- `time` is the local time, as in the game's log and the mod's.
- `video_used_mb` and `video_budget_mb` are the video memory the game uses on its GPU and the budget Windows gives it there, which is what the game sizes its pools from.
- `shared_used_mb` is the system memory the game uses through the GPU.
- `commit_mb` and `working_set_mb` are the process's committed memory and working set.
- A value that could not be read is left empty, and the log names the first failure.
- Every 10 s the log gets one line with the video memory in use, the budget and the peak in those 10 s.

## Exceptions in the log

- The development build logs every exception raised in the game's process to `acevo_perf.log`, one line each, within a quarter second of the raise and stamped with the time it was written.
- A line names the C++ type where the exception is a C++ `throw`, its code otherwise, the thread by its name, and the return addresses from the raise down as module and RVA, the newest first.
- The handler records and passes every exception on, so the game's own crash logger still sees it. Windows' notices for thread names and debug output are left out.
- NVIDIA's camera overlay raises two C++ exceptions at every startup, so a log with none means the handler did not run.
- Where exceptions come faster than 256 a quarter second, the oldest are lost and one line says how many.

## PresentMon

- PresentMon is Intel's frame timing tool (github.com/GameTechDev/PresentMon), signed by Intel, and it reads the frames from Windows without touching the game. Version 2.5.1 measured 0.9.1 alongside the C++ mod and agreed with it.
- Start it before the game, from the session folder.

```powershell
PresentMon-2.5.1-x64.exe --process_name AssettoCorsaEVO.exe --output_file presentmon.csv --qpc_time --v2_metrics --stop_existing_session --terminate_on_proc_exit --no_console_stats
```

- `--qpc_time` writes each frame's start as a performance counter value, so its rows line up with the CSV's `counter`. `--terminate_on_proc_exit` stops it when the game quits.
- The NVIDIA overlay runs a PresentMon session of its own, which `--stop_existing_session` takes over.
- Where it reports that access is denied, it runs from an elevated prompt.

## After the run

- The session's files, `acevo_perf.log`, `acevo_diag.csv`, `presentmon.csv` and the game's newest log, go into `logs/<session>/` in the repository, which git ignores. A game log names the player's Steam account, so it is never committed.
- A frame belongs to the quarter second whose CSV row has the last `counter` before its start. The local time lines the CSV up with the game's log, such as its load and pool sizing lines.
