---
name: DEC-003-diagnostics-live-in-their-own-crate
kind: decision
description: probes, traces and samplers live in acevo-diag, which player builds leave out, and offline tools in their own crate
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
date: 2026-12-13
area: tooling
status: standing
---

## Decision

Every diagnostic, probe, sampler, trace and CSV writer lives in its own crate, `acevo-diag`. The working crates never import it. They report a small set of events through `acevo-core`, and the diagnostics crate listens to them. A player build leaves it out through a cargo feature, so the shipped DLL carries no diagnostic code, and a development build turns it on.

The offline tools, the package reader, the settings editor and log reports, are a separate command line crate that never loads into the game.

The owner asked for it because the C++ mod mixed close to 3,000 lines of developer instruments into its working code.

## Alternatives

- Diagnostics behind runtime switches in the working crates, as the C++ mod had them: the code ships to every player and tangles with the fixes.
- A separate diagnostics DLL: a second module to load and keep in step, for no gain over a feature flag.

## Consequences

- A working crate that needs to be measured gains an event in `acevo-core`, never a call into `acevo-diag`.
- Measuring needs a development build, which is never the one in a release zip.
