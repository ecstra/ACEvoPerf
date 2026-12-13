---
name: DEC-001-rewrite-the-mod-in-rust-for-0-10
kind: decision
description: the mod is rewritten from scratch in Rust for 0.10, aiming at fixes, smoothness, quality of life, frame rate and 6 GB cards
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
date: 2026-12-13
area: foundation
status: standing
---

## Decision

ACEvoPerf is rewritten from scratch in Rust for the game's 0.10, in this repository. When the rewrite is done its history is appended to the ACEvoPerf repository and the C++ files drop from it. Only reference knowledge carries over from the C++ mod, never its code.

The aim is fixes, smoothness, quality of life, frame rate and 1 percent lows, and 6 GB cards that work properly. Performance work, loading work and renderer patches are all in scope. That replaces the C++ mod's rule of fixing only what the engine gets wrong on a small card.

The gotcha that forced it is 0.10 itself. A test on plain 0.10.1 on 2026-12-13 found every fix of the C++ mod already in the game, and the C++ mod's 0.4 halved the frame rate on 0.10.

## Alternatives

- Porting the C++ mod to 0.10: its fixes are now the game's own and every patch it holds is tied to 0.9.1's build.
- A faithful port to Rust: there is no old behaviour left worth keeping as it was.

## Consequences

- Every feature earns its place against 0.10 with the owner's launch and the mod's log.
- The Rust rule's line that a port keeps the old behaviour first does not apply here.
