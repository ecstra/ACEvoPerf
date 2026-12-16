---
name: TODO-002-port-the-tools-to-a-rust-crate
kind: todo
description: the package reader, the settings tool, the exe analysis scripts and the frame time analysis move into a Rust command line crate that never ships
updated: 2026-12-16
links: []
author: ecstra
editor: ecstra
status: done
by: agent
area: tooling
born: 2026-12-13
done: 2026-12-16
---

## What

The tools the work still runs move into a Rust crate of the workspace, a command line program that never ships with the mod. The owner asked for it on 2026-12-13, so nothing reads from the old repository's Python tools after the move.

## Scope

- The game's package reader, the old `kspkg.py`, standard library Python with no compression.
- The video settings reader and writer, the old `acevo_settings.py` and `protodesc.py`, which read the protobuf schema the exe carries through Google's protobuf package. A Rust port can read and write the wire format for the known fields without a crate.
- The exe analysis scripts written in this rewrite's sessions: the build stamp, strings and the code that references them, the callers of a function, RTTI names, RIP relative references and the gflags table.
- The frame time analysis that lines PresentMon up with the diagnostics' CSV files.
- The old `texture_mips.py`'s reading of a texture's header and mips, and the old `telemetry_report.py`'s session summary, read from this rewrite's files. The mip cutting and the C++ mod's telemetry formats stay behind.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | A build spec for the owner's ack, naming any outside crate it would want, such as one for command line arguments | | agent | done |
| 2 | The port, with tests on files laid out as the game's | | agent | done |

## Done when

Every tool the work runs is a command of the Rust crate, and no step reads from the old repository.

Done on 2026-12-16 with BUILD-007, the crate in 548296a and the docs in 50aa609 on `feat/tools-crate`.
