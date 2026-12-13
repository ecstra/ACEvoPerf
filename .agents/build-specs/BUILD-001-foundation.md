---
name: BUILD-001-foundation
kind: build-spec
description: Agent Setup as a project, the rules, slim docs and an empty Rust workspace with green gates
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
status: draft
branch: feat/foundation
born: 2026-12-13
---

## Goal

The repository is ready for the rewrite. Agent Setup is installed as a project, the project's rules and a slim set of reference docs are in the brain, and a Rust workspace builds on a pinned toolchain with Agent Setup's lints, configs and gates green. No crate does anything in the game yet.

## Behaviour

- `cargo build --workspace --locked` on the pinned toolchain builds every crate, and the entry crate's library comes out as `dstorage.dll`.
- A player build of the entry crate pulls in no diagnostics code, and a development build with its `diag` feature pulls in `acevo-diag`.
- A crate that depends on one it may not, a feature crate on another feature crate or any crate but the entry crate on `acevo-diag`, fails `cargo deny check`.
- Unsafe code in any crate but `acevo-sys` and `acevo-hook` fails clippy, and those two opt in only once they hold unsafe code.
- `brain gates` runs the Rust gates, the check and doctor, and all pass.

## Edge cases

- The workspace adds no third party crate, so the approved list under `[bans] allow` in `deny.toml` starts empty and every later crate waits for the owner's word.
- The mutants gate finds no function to mutate in empty crates and passes, which is what an empty change should do.
- `brain gates` runs its gates under bash, which PowerShell on this machine does not have on its PATH, so the gates run from Git Bash.

## Out of scope

- Any export, hook or behaviour inside the game, which is the next branch, the proxy passing everything through.
- Feature crates such as streaming or DLSS fixes, added with their work.
- The offline tools crate, added when the first tool is ported from Python.
- The frame generation add-on and any release packaging.

## Decisions

- DEC-001: rewrite in Rust for 0.10.
- DEC-002: `dstorage.dll` stays the entry point, with the entry in one crate.
- DEC-003: diagnostics in their own crate, left out of player builds.
- DEC-004: no Frame Warp until its runtime can ship.

## Proof

- The output of `brain gates`, green.
- `cargo tree -p acevo-dstorage` without and with `--features diag`, showing `acevo-diag` only in the second.
- A throwaway dependency from one working crate on `acevo-diag`, refused by `cargo deny check`, then removed.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The project's rules, the general one and the one for code inside the game | | agent | pending |
| 2 | The slim reference docs and memories from the C++ mod's brain | | agent | pending |
| 3 | The workspace, the toolchain pin, the lints and the configs | | agent | pending |
| 4 | The gates green | | agent | pending |

