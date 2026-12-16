---
name: DEC-007-acevoperf-replaces-the-game-s-slow-parts-with-its-own-sodium-style
kind: decision
description: the mod stays worth keeping after Kunos' fixes by replacing slow rendering and loading parts with faster ones of its own, standing down clearly on an unknown game build
updated: 2026-12-16
links: [docs/research/replacing-render-steps.md, docs/research/lighter-content-through-the-package.md, docs/research/streaming-ahead-of-the-car.md, docs/research/loading-and-stutter-leads.md, docs/research/staying-working-across-game-updates.md, todos/TODO-005-keep-the-mod-working-through-game-updates-such-as-0-10-2.md]
author: ecstra
editor: ecstra
date: 2026-12-16
area: foundation
status: standing
---

## Decision

Kunos announced 0.10.2 as a hotfix for the critical bugs, which may fix what the mod fixes today. To stay worth keeping after that, ACEvoPerf becomes for AC EVO what Sodium is for Minecraft, a mod that replaces the game's slow rendering and loading parts with faster ones of its own, for ordinary hardware. The owner set it on 2026-12-16 and is willing to go as deep as "Rewriting the renderer, more than just dstorage, as we need".

- Frame rate work covers free roam, normal tracks and multiplayer.
- Hard optimizations come first. The DLSS frame generation add-on for RTX 20 and 30 cards stays an opt in add-on for later, "just cherry on top".
- Breaking on a game update is accepted, as Sodium breaks on each Minecraft update, "as long as we have a proper mechanism that states 'perf mod isnt loaded cuz this game version isnt supported' or something".

## Alternatives

- A platform or mod loader other mods build on, as Fabric is for Minecraft. A loader brings players no speed of its own, and Kunos' own modding tools could make it pointless.
- Fixing only the bugs the game has today. A hotfix that fixes them leaves the mod with nothing to offer.
- Tuning the DLSS preset per card. The owner dropped it since DLSS is always optional.

## Consequences

- Every patch keeps naming the game build it was read from and stands down on any other build, one feature at a time, with one clear message to the player, as `docs/research/staying-working-across-game-updates.md` recommends.
- The work starts by timing each render step on the GPU, since the research ranks its leads on other games' numbers until that measurement exists.
- The leads are in `docs/research/replacing-render-steps.md`, `docs/research/lighter-content-through-the-package.md`, `docs/research/streaming-ahead-of-the-car.md` and `docs/research/loading-and-stutter-leads.md`.
- Linux through Proton stays supported in every feature, as DEC-006 says.
