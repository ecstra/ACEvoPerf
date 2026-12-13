---
name: game-logs
kind: doc
description: where the game keeps its logs and which lines matter, checked on 0.10.1
updated: 2026-12-13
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

## Lining up with the proxy's log

- On 2026-12-12 the proxy's own log started at `14:42:30.312` and the game's at `14:42:30.553`. Both
  use the wall clock, so their lines can be lined up directly.

Sources are the C++ mod's brain, `docs/ops/telemetry.md`, `memory/handled-faults-stall-the-game.md`
and `docs/research/texture-streamer-flip-2026-09-13.md`, plus the 0.10.1 logs.

