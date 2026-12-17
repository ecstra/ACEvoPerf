---
name: BUILD-010-time-each-render-step-on-the-gpu-in-the-development-build
kind: build-spec
description: a development build times each command list the game submits on the GPU, names it, writes it beside PresentMon's frames, and acevo-tools prints each step's cost per frame
updated: 2026-12-17
links: [todos/TODO-007-time-each-render-step-on-the-gpu-in-the-development-build.md, decisions/DEC-007-acevoperf-replaces-the-game-s-slow-parts-with-its-own-sodium-style.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/gpu-step-timing
born: 2026-12-17
done: 2026-12-17
---

## Goal

Every lead DEC-007 names is ranked on other games' numbers. This gives ACE's own, the GPU time of each render step per frame in free roam and on a track, from a development build and one launch by the owner (TODO-007).

## Behaviour

- A development build times on the GPU each command list the game submits to its graphics and compute queues, with timestamp queries the mod places between the game's own command lists in the same submission. A player build carries none of it.
- Each list is named by the debug name the game gave it, read back through `GetPrivateData` with `WKPDID_D3DDebugObjectNameW`, and each queue by its own name the same way, so names set before the hooks went in still count. A list with no name is labelled by its queue and its place in the submission.
- The rows go to `gpu_steps.csv` in the session folder, one per timed list, with the performance counter at the list's GPU start and end through the queue's clock calibration, the queue, the list's name and its GPU milliseconds, so they line up with PresentMon's frames and `acevo_diag.csv`.
- Every 10 s the log gets one line with the five steps that took the most GPU time in that window. The exit summary names every step seen with its share of the GPU time, how many submissions went untimed, and whether the game names its command lists at all.
- `acevo-tools steps <session> [NAME=HH:MM:SS-HH:MM:SS...]` prints each step's mean and 95th percentile GPU milliseconds per frame in each named stretch, counting frames from the session's `presentmon.csv`, and the steps that differ most between the first two stretches, such as free roam against a track.
- The hooks take the game's device from the first DirectStorage queue the game creates, whose description carries it, so they hook whatever device the game uses, NVIDIA Streamline's wrapper or the runtime's own. They patch the vtable slot of `ExecuteCommandLists` that every queue of that kind shares, after checking it holds a function inside a loaded module, and the mod's own command lists come from the queue's own device, so they belong to the same layer as the game's.

## Edge cases

- A submission the mod cannot time at once, since its query slots are still in flight on the GPU or another thread holds the timer's state, goes to the game unchanged and counts as untimed. The hook never waits on a fence or a lock.
- A panic in the hook hands the game's call on unchanged, and the timing stops for the rest of the session with one line in the log.
- Copy queues pass through untimed. A queue whose timestamp frequency or clock calibration cannot be read passes through untimed, with one line.
- A submission longer than the timer's slots times the lists that fit and passes the rest through untimed, counted.
- A game that never passes a device to DirectStorage leaves the timing off with one line, and the game runs as before.
- A disk that stops taking rows stops the CSV with one line, and the log lines go on.
- Compute queue work overlaps graphics work, so the summary's shares are of the summed GPU time, not of the frame, and it says so.
- A stretch in `steps` with no PresentMon frames prints the step totals with no per frame figure, and says why.
- Under Proton the same hooks run on vkd3d-proton's objects, untested on the reference machine.

## Out of scope

- Timing inside a command list, draw by draw or pass by pass, where the game records several passes in one list.
- A hook on Present, frames counted in the mod, or any change to what the game draws.
- Multiplayer runs, which a later launch makes with the same tool.

## Decisions

- No outside crate. The D3D12 and DirectStorage entries the timer calls are written by hand in `acevo-sys` beside the DXGI ones, with an assertion on every slot's position.
- The device comes from DirectStorage, since the exe imports no `D3D12CreateDevice` and creates its device through NVIDIA Streamline at run time, while every DirectStorage call already passes through the mod.
- Frames come from PresentMon, which the measuring routine already records, so the mod needs no swap chain hook.

## Proof

- `brain gates` green, with tests on the labels of named and unnamed lists, the row format, the GPU tick to counter conversion, the 10 s line and the exit summary from fixed timings, and `steps` on a small session the test builds.
- The owner's development launch of free roam and the Nürburgring, with PresentMon running, leaves `gpu_steps.csv` in its session folder, the log names the steps, and `acevo-tools steps` prints both stretches. The launch also shows whether the game names its command lists.

## Changes

- 2026-12-17, the launch ran on 0.10.2, which the game updated to that day, since the timer hooks DirectStorage and Direct3D 12 and no game offset. The game names every list, and the timer caught about 96 percent of the GPU busy time, as `docs/research/free-roam-gpu-steps-2026-12-17.md` says. With the build unknown the exit hooks stood down, so the log had no GPU summary, and the 10 s lines and the CSV carried the run.
- 2026-12-17, the game records its heaviest steps as `drawcallChunk` lists after the step they belong to, and names each step twice, `#0` and `#1`. The steps command lists those apart, so the first reading gave each chunk to its step with a script, and TODO-008 makes the command do it.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The D3D12 and DirectStorage entries in acevo-sys | | agent | done |
| 2 | The DirectStorage factory hook that hands over the game's device | | agent | done |
| 3 | The queue hook that times the game's command lists | | agent | done |
| 4 | The labels, rows and summaries in acevo-diag | | agent | done |
| 5 | The steps command in acevo-tools | | agent | done |
| 6 | The measuring doc | | agent | done |
| 7 | The gates green | | agent | done |
| 8 | The owner's launch | | agent | done |

