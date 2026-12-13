---
name: BUILD-002-pass-through-proxy
kind: build-spec
description: the entry crate's dstorage.dll hands every DirectStorage call to the game's own runtime and logs what it found
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
status: closed
branch: feat/passthrough-proxy
born: 2026-12-13
done: 2026-12-13
---

## Goal

The entry crate's `dstorage.dll` loads into 0.10.1, hands every DirectStorage call to the game's own runtime unchanged, and writes `acevo_perf.log` saying what it found. With it installed the game behaves exactly as it does without it. Every later feature builds on it.

## Behaviour

- The DLL exports `DStorageGetFactory`, `DStorageSetConfiguration`, `DStorageSetConfiguration1` and `DStorageCreateCompressionCodec`, the four names Microsoft's `dstorage.dll` exports.
- On the first call into any of them, the mod loads `dstoragecore.dll` from the game's folder, the core the game has already loaded, resolves its three `...Core` entry points and reads its `DStorageSDKVersion`, once for the whole process.
- Each export calls the matching core entry point with the game's arguments untouched and returns its result. `DStorageSetConfiguration` first widens the game's struct to the core's, copying all seven fields and leaving `ForceFileBuffering` off, as Microsoft's forwarder does.
- `acevo_perf.log` in the game folder starts empty at each launch. Each line opens with the local time to the millisecond, as the game's own log does, so the two line up. It gives the mod's version, the exe's build stamp and whether it is a known build (`0x6B1BDFE2` is 0.10.1+release.112), the core's SDK version, and each export's first call with its result.
- A panic in the mod's own work never unwinds into the game. The export answers with the core's result where the core is loaded, and with `E_FAIL` where it is not.

## Edge cases

- Two game threads making their first call at the same moment share one setup and get the same core.
- The core cannot be loaded or lacks an entry point. The export returns `E_FAIL` and the log names what was missing, so the game fails as it would with a broken DirectStorage install.
- The log file cannot be created, in a read only folder for one. The mod forwards as usual and logs nothing.
- An unknown exe build. The log says so, and the pass through works the same, since it depends on no build.
- No line names a path that could carry a user name. The core is logged as the one in the game folder.

## Out of scope

- Wrapping the factory or the queues, any patch or hook, and the ini file.
- The diagnostics crate and the log of the game's DLSS calls, which come with the plan's next step, measuring free roam.

## Decisions

- DEC-002: the entry crate holds what makes the mod a `dstorage.dll`.
- The entry crate holds the four exports' `#[unsafe(no_mangle)]` and the unsafe calls that hand the game's pointers to `acevo-hook`, and nothing else unsafe. The rule for code inside the game is updated to say so.
- The mod loads the game's own core and ships none, so the zip carries no Microsoft file.
- New crates, each on the owner's word and then on the approved list in `deny.toml`:
  - `windows-sys` 0.101.0 with `windows-link` 0.101.0, Microsoft's Win32 bindings, for loading the core and reading the local time.
  - `thiserror` 2.0.21 with `thiserror-impl` 2.0.21, `proc-macro2` 1.0.107, `quote` 1.0.47, `syn` 3.0.10 and `unicode-ident` 1.0.27, which the Rust rule names for a library's error types.

## Proof

- `brain gates` green.
- `dumpbin /exports` on the built DLL, listing the four names.
- Unit tests for the struct widening, the log line format, the build stamp read from an exe header and its lookup, and the panic guard answering with its fallback.
- The owner's launch on 0.10.1 with the DLL installed, through the main menu, a track and free roam, then quit. The game behaves as it does without the mod, and `acevo_perf.log` shows the lines above. The stock `dstorage.dll` is copied aside before the install and put back after.

## Changes

- The dependency direction moved out of `deny.toml` into a test in `acevo-core`, `tests/crate_direction.rs`, since cargo-deny refuses a crate named on both its approved list and a deny list with wrappers. A throwaway dependency of `acevo-hook` on `acevo-diag` failed it as `acevo-hook on acevo-diag`, and the rule for code inside the game now names the test.
- One test written first was wrong about the header layout. Its PE offset of `0xF8` left the signature inside the file, so it now points at `0xFE`, where the signature itself runs past the end.
- The loader, the clock and the exports only call into Windows or the game's core, so `.cargo/mutants.toml` leaves them out of the mutants gate with that reason, and the owner's launch proves them.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Tests for the widening, the log format, the build stamp and the guard, failing first | | agent | done |
| 2 | The bindings, the core loader and the logger | | agent | done |
| 3 | The four exports in the entry crate, and the rule's line on its unsafe code | | agent | done |
| 4 | The gates green and the exports listed | | agent | done |
| 5 | The owner's launch | | agent | done |

