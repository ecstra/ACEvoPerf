---
name: BUILD-001-foundation
kind: build-spec
description: Agent Setup as a project, the rules, slim docs and an empty Rust workspace with green gates
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
status: closed
branch: feat/foundation
born: 2026-12-13
done: 2026-12-13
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
- `brain gates` runs its gates under bash, which PowerShell on this machine does not have on its PATH, so the command runs with Git's `bin` folder put in front of PATH for that one call.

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

- The output of `brain gates`, green on 2026-12-13, with `dstorage.dll` built under `target/debug`.
- A throwaway dependency of `acevo-core` on `acevo-diag`, refused by `cargo deny check bans` as `crate 'acevo-diag = 0.0.0' is explicitly banned`, then removed.

## Changes

- The crates carry no dependencies on each other yet, since cargo 1.100 warns on a dependency nothing uses. The edges, the entry crate's `diag` feature and the `cargo tree` proof of it arrive with the code that uses them on the proxy branch, so the second Behaviour line moves there.
- `allow-workspace` in `deny.toml` is off, since cargo-deny lets the project's own crates past its deny list while it is on, and the dependency direction would hold nothing.
- `clippy.toml` names `DirectStorage` as a plain word for the docs lint.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The project's rules, the general one and the one for code inside the game | | agent | done |
| 2 | The slim reference docs and memories from the C++ mod's brain | | agent | done |
| 3 | The workspace, the toolchain pin, the lints and the configs | | agent | done |
| 4 | The gates green | | agent | done |

