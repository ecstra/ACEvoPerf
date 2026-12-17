---
name: TODO-009-acevo-tools-finds-a-new-build-s-patch-spots-by-their-anchors
kind: todo
description: a port command that finds each patch spot again in a new game exe from its bytes and neighbours and prints the new build's table for review, as 0.10.2 was ported by hand
updated: 2026-12-17
links: [todos/TODO-005-keep-the-mod-working-through-game-updates-such-as-0-10-2.md, docs/ops/reading-the-game-s-code-and-memory.md, docs/research/staying-working-across-game-updates.md]
author: ecstra
editor: ecstra
status: open
by: agent
area: tooling
born: 2026-12-17
---

## What

On 2026-12-17 the patch spots for 0.10.2 were found with a one off script over the exe, by each spot's bytes with call targets as wildcards and their distances apart, as `docs/ops/reading-the-game-s-code-and-memory.md` records. The research in `docs/research/staying-working-across-game-updates.md` recommends a port command that does this from anchors kept beside each spot.

## Why

Kunos ships updates every few weeks, and the mod stands down on each until its table is written. A command that prints the new table makes a hotfix a matter of minutes plus the owner's launch.

## Done when

`acevo-tools exe port` reads the newest known build's table, finds each spot in the given exe by its bytes and its distance from its neighbours, refuses a spot found more than once or not at all, reads each thunk off its call and each setting off its flag, and prints a `Build` table for `crates/acevo-sys/src/game.rs`. Run on the 0.10.2 exe, it prints the table written by hand.
