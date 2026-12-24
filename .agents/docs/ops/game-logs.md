---
name: game-logs
kind: doc
description: where the game keeps its logs and which lines matter, checked on 0.10.1, and how the mod's own log reads
updated: 2026-12-22
links: []
author: ecstra
editor: ecstra
---

# Game logs

What follows was verified on 0.10.1 from the game's own logs, except lines that say they come from
0.9.1.

## Where they are

- `%USERPROFILE%\Saved Games\ACE\Logs\log-YYMMDD-HHMMSS.txt`, one file per launch.
- A log names the player's Steam account id on its websocket lines, so a game log is never committed
  or published as it is.
- On 0.9.1 the files started with NUL bytes, so a plain `grep` stopped at "Binary file matches" and
  dropped every later line. `grep -a`, or reading the file as text, gets all of it.

## Lines that matter

- The build: the first lines name it, `0.10.1+release.112` on the current install.
- `[crash] Exception Detected`: the crash logger prints a symbolised stack for every first chance
  exception in the process, even one a handler then catches. On 0.10.1 it fires at startup from
  NVIDIA's camera overlay. On 0.9.1 each one stalled the faulting thread 120 to 210 ms, and proxy code
  showed up as `DSTORAGE.dll` with meaningless export names. Mod code must never probe memory by
  faulting.
- `Video Settings`: the full live video settings as JSON, printed at every startup.
- `[LoadingProfiler]`: each load's phases and total. The Nürburgring loaded in 23.46 s. Free roam took
  22.25 s on 2026-12-12 and 31.35 s on 2026-12-13 right after the shader caches were cleared, with the
  physics scene about 5 to 6 s of it.
- `[Tile Pool]` and `[Mesh Streamer]`: the pool sizing, `[Tile Pool] sized to 1024 MB` at startup and
  then lines such as `[Tile Pool] remainder 2897 MB -> texture pool 1158 MB (was 1024)` and
  `[Mesh Streamer] remainder 2897 MB -> mesh budget 1158 MB`. They come again at later loads.
- `[DirectStorage] staging buffer`: the staging size, 128 MB with no mod.
- Free roam: shows up as loading `content\tracks\eifel\eifel.scene`, with terrain collision
  "streamed around cars, 230 quadrants" and no `Game Started!` line. Track sessions logged
  `Game Started!` on 0.9.1.
- Streamline: on the RTX 3060 it logs `Disabling DLSS-G since it is not supported on current
  hardware` and ignores `sl.dlss_g` and `sl.dlss_nr`.

## Switches and older lines

- `-log_info=<logger>` and `-log_debug=<logger>` on the command line raise one logger's level (0.9.1).
  `-log_debug=rendering` added pipeline cache lines and `Camera Cut this frame`.
- `[Monitor]` lines name the adapter each monitor hangs off (0.9.1).
- The `Request session start` memory reading sat 0 to 306 MB above the settled menu value on 0.9.1,
  so it is a poor memory figure.

## The mod's log

- `acevo_perf.log` in the game folder, one per launch, from a player build and a development build
  alike. At each launch the last one moves to `acevo_perf.previous.log`, replacing the one before,
  so a relaunch after a crash or a hang keeps the log it happened in. Where the move fails, the new
  log is written over the old one and its first line says so.
- Every line reads `[HH:MM:SS.mmm] <level> [<feature>] <message>`. The level is `info`, `warning` or
  `error`. The feature names the part that wrote it, `mod` for the load, the header and the summary,
  `dstorage` for the DirectStorage calls, `tile-wait`, `pool-sizing`, `culling`, `ground`, `decompression`, `diag` in a development build, and `log` for
  the log's own lines.
- It opens with a header from `[mod]`. First come the mod's version and the commit it was built
  from, then the game build and the exe's stamp, then the system, then one line per hardware GPU with
  its driver version and the video memory budget DXGI reports. Each feature's own start lines follow.
- The system is Windows' name and version. Under Wine or Proton it is the Wine version and the host
  Wine reports, such as `Wine 9.0 on Linux 6.12.1`, and the Windows version Wine pretends to be is
  left out. Under Wine each GPU line says its budget is not trusted. A value that cannot be read
  reads `unknown`.
- On a game build the mod does not know, the header says every patch stands down and DirectStorage
  only passes through. The first launch on that build also shows the player one message box saying
  ACEvoPerf is off on this game version and an update will follow on the GitHub releases page, from a
  thread of the mod's own so the game never waits on it. A `[mod]` line says whether the box showed
  or the player was told before. The builds the player was told about are kept one exe stamp a line
  in `%LOCALAPPDATA%\ACEvoPerf\unsupported_versions.txt`, and deleting it shows the box again.
- Where the game quits cleanly, the log ends with a summary of what each part did, written once as
  the game calls its exit, `TerminateProcess` on itself or the C runtime's `exit` or `_exit`, which
  hooks on the exe's import slots catch, since the game ends itself with no window closing first. The
  tile wait gives its stops on the full tile pool, the stuck loads it cancelled and the longest the
  frames stood still while a load waited. The ground gives the tiles it measured. The textures' order gives its
  passes, the share of the asks the screen needed, the room it counted out and its longest pass. A crash or a killed game leaves no summary, and so does a
  game build the mod does not know, since the exit hooks stand down on it like every patch.
- Every line is scrubbed before it is written. The profile folder becomes `%USERPROFILE%`, the user
  name `%USERNAME%` and the computer name `%COMPUTERNAME%`. Under Proton the Linux home folder becomes
  `$HOME`, in both its `/home/<name>` and `Z:\home\<name>` spellings, and the Linux user `$USER`.
  Folders match in any letter case with slashes either way, and names only as whole words.
- A development build also keeps a copy in its session folder, as the measuring doc says.

## Lining up with the proxy's log

- On 2026-12-12 the proxy's own log started at `14:42:30.312` and the game's at `14:42:30.553`. Both
  use the wall clock, so their lines can be lined up directly.

Sources are the C++ mod's brain, `docs/ops/telemetry.md`, `memory/handled-faults-stall-the-game.md`
and `docs/research/texture-streamer-flip-2026-09-13.md`, plus the 0.10.1 logs. The mod's log is
described from this repository's code, `crates/acevo-core/src/log.rs` and the files beside it.

