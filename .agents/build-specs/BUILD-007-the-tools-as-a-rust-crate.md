---
name: BUILD-007-the-tools-as-a-rust-crate
kind: build-spec
description: the package reader, the settings tool, the exe analysis, the frame time analysis and the hang reading become commands of a Rust program that never ships
updated: 2026-12-16
links: [todos/TODO-002-port-the-tools-to-a-rust-crate.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/tools-crate
born: 2026-12-13
done: 2026-12-16
---

## Goal

Every tool the work runs is a command of one Rust program in the workspace, `acevo-tools`, which never ships with the mod, so nothing reads from the old repository's Python tools or from scripts kept outside the repository (TODO-002).

## Behaviour

- `acevo-tools pkg info|list|extract|cat|verify|stats` reads the game's `content.kspkg` as the old `kspkg.py` did. The table of contents is the last 64 MB of the package, or 32 MB on older builds, in 256 byte slots sorted by an FNV-1a 64 hash of the path in UTF-16LE, each a NUL padded path of `0xE4` bytes, `u16` flags (bit 0 a folder, bit 8 a ciphered payload), `u16` path length, then `u64` hash, size and offset. The table and the ciphered payloads are XORed with the key `c1 35 11 7d a9 21 97 9f` indexed by the offset inside the entry. Extract never writes outside its output folder, and a slot that cannot be read is left out with a warning.
- `acevo-tools settings show|set|restore` reads and writes the game's protobuf settings files, `video.videosettings` by default, with the schema the exe carries, as the old `acevo_settings.py` and `protodesc.py` did. It finds each embedded `FileDescriptorProto` by its `.proto` name, reads the messages, fields and enums it needs from the wire format, prints a settings file as text, sets a field by its dotted path, and writes it back with every field it does not touch kept byte for byte. Every write and restore keeps a dated backup first. The old tool's settings profiles stay behind, since a menu setting is the player's own choice.
- `acevo-tools exe stamp|strings|refs|callers|rtti|flags|bytes` reads the game's exe as the analysis scripts of this rewrite's sessions did: the build stamp, a string's RVA and the code that references it, the calls to a function through its jump thunks, the RTTI name behind a vtable, the gflags registrations with their storage and defaults, and the bytes at an RVA.
- `acevo-tools texture <name>` reads a cooked texture's header from the package, its `TextureMetadata` protobuf, as the old `texture_mips.py` did: its size, format and mip count, and from its tiling information where each mip's 64 KB tiles sit in the `.texturemips` payload, so a texture's cost in the tile pool is known by mip.
- `acevo-tools frames` sums up one session folder as the old `telemetry_report.py` did for the C++ mod, from this rewrite's files: PresentMon's CSV lined up with the diagnostics' CSV by the performance counter, the pools file, the GPU's clocks, temperature, power and slowdown reasons logged once a second from `nvidia-smi`, and the load lines of the game's log. Each named stretch gets its frame rate, 1 percent low, frame and GPU busy medians, the video memory and commit it held, the tile pool's use and the GPU's clock and slowdown reasons.
- `acevo-tools hang` drives Microsoft's `cdb` against a running game or a dump, as the session's PowerShell script did: the threads' stacks, and the resource manager worker caught in the tile wait with the pool and the flag it reads.
- The game folder comes from `ACEVO_GAME_DIR` or a path option, never from a guessed path.

## Edge cases

- A package, exe or settings file laid out unlike the build it was read from fails with a message naming what did not match, never with a panic.
- A settings path that names no field, or a value of the wrong kind, fails before anything is written.
- A command run with the game open writes nothing to the game's files, and says so.

## Out of scope

- The old `texture_mips.py`'s cutting of a mip chain, a 0.9.1 fix for the trackside screens that 0.10 fixed itself.
- The old `telemetry_report.py`'s reading of the C++ mod's own telemetry files, which the rewrite does not write.
- A disassembler. `cdb` stays the tool for code, driven by the `hang` command.

## Decisions

- No new outside crate. The command line, the CSV and the protobuf wire format are read by hand, as each is small, and errors use `thiserror`.
- `acevo-tools` depends on `acevo-core`, for the exe stamp reader, and on `acevo-hook`, for the local date a backup is named by, and nothing depends on it, so the crate direction test holds it with no change.
- Its output goes through `std::io::Write` on the standard streams, since the workspace denies `print!`.

## Proof

- `brain gates` green, with tests on files built in the test and laid out as the game's: a small package with ciphered and plain entries and a folder, a settings file and a schema with nested messages and enums, an exe image with sections, an exception directory, a thunk and a vtable with its RTTI, and PresentMon and diagnostics CSVs.
- The ported commands give the same answers as the Python tools on the real game files: the package's entry count and a file's bytes, the owner's settings shown and one value set and restored on a copy, and this session's RVAs, strings and callers.

## Changes

- 2026-12-16, `exe flag NAME` ports the session's `flag_refs.py`, which prints where a flag keeps its value and its default and the code that points at each, since `exe flags` keeps `flags_scan.py`'s five columns and shows no storage. The `string-refs` command is gone, as `exe strings` already prints each string with the code that references it.
- 2026-12-16, `texture` prints the tiles each mip takes in the tile pool after the old tool's lines, which the Behaviour line asks for and `texture_mips.py show` never printed.
- 2026-12-16, the package globs read `[...]` classes as Python's `fnmatch` does, which the first port left out.
- 2026-12-16, `acevo-tools` depends on `acevo-hook` too, as Decisions says, for `local_date_time`, which `acevo-hook` gains beside `local_time` and `acevo-core` gains the `LocalDateTime` it returns.
- 2026-12-16, the `hang` command is wired to cdb but not run against a hung game, since none was at hand. Its parsing is tested on the saved cdb output of the 2026-12-13 hangs.

## Progress

Done on 2026-12-16 in `crates/acevo-tools`, every part in the crate and wired into `main.rs`. Checked against the Python tools on the real game files.

- `pkg info`, `stats` and `verify` give the same output as `kspkg.py` on the real package, 151,838 entries and 0 hash mismatches, and `list`, `cat` and `extract` matched byte for byte in the port's own run.
- `settings show` gives the same 179 lines as `acevo_settings.py show` on the owner's settings, and setting two values on a copy gives the same bytes as the Python tool. A restore gives back the original bytes.
- `texture` gives the same lines as `texture_mips.py show`, with the tile lines after them.
- `exe stamp`, `strings`, `refs`, `callers`, `rtti` and `flags` match the session's scripts on the 0.10.1 exe, and `exe flag tile_pool_mb` names its value at RVA `0x7203520`, which the pool sizing reads.
- `frames` matches `pm_analyse.py` byte for byte and the numbers recorded for the five pool launches of 2026-12-13.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Tests for the package, the settings, the exe and the frames readers, failing first | | agent | done |
| 2 | The package and the exe readers | | agent | done |
| 3 | The settings reader and writer | | agent | done |
| 4 | The frames and hang commands and the command line | | agent | done |
| 5 | The gates green | | agent | done |
| 6 | The answers checked against the Python tools on the real game files | | agent | done |

