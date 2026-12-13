---
name: BUILD-007-the-tools-as-a-rust-crate
kind: build-spec
description: the package reader, the settings tool, the exe analysis, the frame time analysis and the hang reading become commands of a Rust program that never ships
updated: 2026-12-13
links: [todos/TODO-002-port-the-tools-to-a-rust-crate.md]
author: ecstra
editor: ecstra
status: draft
branch: feat/tools-crate
born: 2026-12-13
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
- `acevo-tools` depends on `acevo-core` alone, for the exe stamp reader, and nothing depends on it, so the crate direction test holds it with no change.
- Its output goes through `std::io::Write` on the standard streams, since the workspace denies `print!`.

## Proof

- `brain gates` green, with tests on files built in the test and laid out as the game's: a small package with ciphered and plain entries and a folder, a settings file and a schema with nested messages and enums, an exe image with sections, an exception directory, a thunk and a vtable with its RTTI, and PresentMon and diagnostics CSVs.
- The ported commands give the same answers as the Python tools on the real game files: the package's entry count and a file's bytes, the owner's settings shown and one value set and restored on a copy, and this session's RVAs, strings and callers.

## Progress

Paused on 2026-12-13 when the session's budget ran out, before the move to the `0.5` branch.

- The command line parser, `crates/acevo-tools/src/cli.rs`, is in the crate with 17 tests, and every planted bug is caught. `main.rs` is a stub that only parses.
- The other parts were ported in four scratch crates of their own, each following `logs/tools-port/RULES.md`, and copied to `logs/tools-port/` on the reference machine, which git ignores. Each holds its own `Cargo.toml` with the workspace's lints.
- `pkg`, `glob.rs` and `pkg.rs`. 67 tests pass, fmt and clippy are clean, and `glob.rs` catches every planted bug. `pkg.rs` still lets one through, the chunk size shift at line 40, and one times out at line 297. The comparison with `kspkg.py` on the real package was not run.
- `settings`, `wire.rs` and `schema.rs`. 59 tests pass and clippy was clean before `schema.rs` was added. `settings.rs` and `texture.rs` are one line stubs still to write. Fmt and the planted bugs were never run.
- `exe`, `pe.rs`. 36 tests pass, the checks on the real exe pass, and its flags table matches `flags_scan.py` line for line. Clippy and the planted bugs were not run, and `examples/pe_cli.rs` is a scratch helper to drop.
- `frames`, `csv.rs`, `frames.rs` and `hang.rs`. 43 tests passed before one test in `csv.rs` changed, and clippy has 6 errors open. The planted bugs and the comparison with `pm_analyse.py` on the real session folders were not run.
- To pick up, each part is finished in its scratch crate first, its tests, clippy and planted bugs clean, then its files are copied into `crates/acevo-tools/src/`, declared in `lib.rs` and wired into `main.rs`, with `acevo-core` added back to the crate's dependencies for the exe stamp. The answers are then compared with the Python tools in the old repository, which stays until they match.
## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Tests for the package, the settings, the exe and the frames readers, failing first | | agent | pending |
| 2 | The package and the exe readers | | agent | pending |
| 3 | The settings reader and writer | | agent | pending |
| 4 | The frames and hang commands and the command line | | agent | pending |
| 5 | The gates green | | agent | pending |
| 6 | The answers checked against the Python tools on the real game files | | agent | pending |

