---
name: DEC-008-speed-comes-first-and-better-looks-come-later-as-an-option
kind: decision
description: the mod reaches 80 fps in free roam before it spends any time on a better picture, and every visual upgrade stays optional
updated: 2026-12-22
links: [docs/research/visual-upgrades-for-later.md, docs/research/ranked-methods-for-free-roam.md, decisions/DEC-007-acevoperf-replaces-the-game-s-slow-parts-with-its-own-sodium-style.md]
author: ecstra
editor: ecstra
date: 2026-12-22
area: render
status: standing
---

## Decision

The mod gets free roam to 80 fps first. Visual upgrades in the way Custom Shaders Patch brought them to the first Assetto Corsa come after that, and each one is optional. The owner settled it on 2026-12-22, answering "I'd get to 80 fps first and make every visual upgrade optional" with "yeah thats the plan. Just exploring now and saving thats all."

## Alternatives

- Upgrading the picture beside the speed work. It would spend the time the speed work frees before free roam is smooth.
- Leaving looks out for good. The lighting is cheap next to the geometry, so once the geometry fixes land there is time to spend, and the owner asked for it.

## Consequences

- The speed work is judged by the same picture, so nothing in it may change what a player sees beyond the game's own noise.
- A visual upgrade ships switched off or as a clear choice, with its cost named, and never shows a player more than others see online.
- The leads wait in `docs/research/visual-upgrades-for-later.md`.
