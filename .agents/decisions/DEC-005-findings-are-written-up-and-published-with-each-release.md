---
name: DEC-005-findings-are-written-up-and-published-with-each-release
kind: decision
description: each proven root cause and fix gets a dated plain write-up kept in the repository and published with its release, and a report to Kunos waits for the owner
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
date: 2026-12-13
area: project
status: standing
---

## Decision

Every finding about the game, a root cause or a fix the mod proves, gets a dated write-up in plain words kept in the repository as it is proven. It says what was wrong, how it was found and how the mod deals with it. The write-ups go out with the release they belong to, so the public record names ACEvoPerf as the source before the game ships anything like it. A report to Kunos is drafted only when the owner says so.

The owner set it on 2026-12-13, after 0.10 shipped the C++ mod's staging buffer cap with no credit, in the words "this time we must somehow ensure that they credit us in-case we make another breakthrough", and the write-ups make sense to keep even before any report.

## Alternatives

- A licence on the code: protects the code only, never an idea or a fix the game reimplements.
- Reporting each finding to Kunos at once: credit then rests on them, and the public has nothing to check it against.
- Write-ups kept as findings are proven, published with releases: chosen.

## Consequences

- A bug's evidence and analysis in the brain are the write-up's source, so they carry dates and the sessions they came from.
- A write-up says what the mod does in the game's own terms and never ships the game's code.
