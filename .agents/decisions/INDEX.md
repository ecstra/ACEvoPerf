---
name: decisions-index
kind: doc
description: index of every decision taken, newest first
updated: 2026-12-24
links: [INDEX.md]
---

# Decisions Index

Every decision taken, newest first.
Built by the brain tool from the folder it lists.

- [DEC-009](DEC-009-the-mod-goes-from-mit-to-the-gpl-with-0-5.md), 0.5 and later are under the GNU GPL version 3 alone, with a permission to run inside the closed game, so whoever shares a changed version shares its code too
- [DEC-008](DEC-008-speed-comes-first-and-better-looks-come-later-as-an-option.md), the mod reaches 80 fps in free roam before it spends any time on a better picture, and every visual upgrade stays optional
- [DEC-007](DEC-007-acevoperf-replaces-the-game-s-slow-parts-with-its-own-sodium-style.md), the mod stays worth keeping after Kunos' fixes by replacing slow rendering and loading parts with faster ones of its own, standing down clearly on an unknown game build
- [DEC-006](DEC-006-linux-through-proton-is-supported-from-0-5-untested.md), one DLL serves Windows and Proton, tells Wine apart at startup and never trusts the budget under it, stated as untested
- [DEC-005](DEC-005-findings-are-written-up-and-published-with-each-release.md), each proven root cause and fix gets a dated plain write-up kept in the repository and published with its release, and a report to Kunos waits for the owner
- [DEC-004](DEC-004-no-frame-warp-until-its-runtime-can-ship.md), Reflex 2 Frame Warp waits until NVIDIA ships a runtime the mod may redistribute
- [DEC-003](DEC-003-diagnostics-live-in-their-own-crate.md), probes, traces and samplers live in acevo-diag, which player builds leave out, and offline tools in their own crate
- [DEC-002](DEC-002-dstorage-dll-stays-the-entry-point.md), the mod keeps loading as dstorage.dll, with the entry in one crate the rest of the mod never depends on
- [DEC-001](DEC-001-rewrite-the-mod-in-rust-for-0-10.md), the mod is rewritten from scratch in Rust for 0.10, aiming at fixes, smoothness, quality of life, frame rate and 6 GB cards
