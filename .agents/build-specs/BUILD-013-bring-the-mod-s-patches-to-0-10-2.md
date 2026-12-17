---
name: BUILD-013-bring-the-mod-s-patches-to-0-10-2
kind: build-spec
description: the hang guard, the pool capture and the exit summary work on 0.10.2+release.122 again, through a table of patch spots per game build
updated: 2026-12-17
links: [todos/TODO-005-keep-the-mod-working-through-game-updates-such-as-0-10-2.md, docs/research/staying-working-across-game-updates.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/port-0-10-2
born: 2026-12-17
done: 2026-12-17
---

## Goal

0.10.2+release.122 came out on 2026-12-17 and every patch stood down on it, as built (TODO-005). This brings them back on it, and gives each game build a table of its own, so the next update adds a table and nothing else.

## Behaviour

- On 0.10.2+release.122, exe stamp `0x6B22C5E3`, the header names the build, the hang guard after free roam installs, the exit summary is written, and in a development build the pool capture and the `tile_pool_mb` experiment work, as on 0.10.1.
- On 0.10.1+release.112 all of it works as before.
- Each build's patch spots sit in one table in `acevo-sys`, read from that build's exe, and the hooks pick the table by the exe's stamp. Every patch still checks the exact bytes it replaces before it writes, and stands down with one line on any other stamp or any byte that differs.
- The game's structure offsets the mod reads, the frame counter's pointer, the renderer's streaming object, the tile pool and its counts and the mesh budget, are shared by both builds, since 0.10.2's code reads them through the same instructions.
- A game build the mod knows by name and a build whose patch spots it holds are the same list, which a test holds.
- The once per version box no longer shows on 0.10.2, since it is now a known build.

## Edge cases

- A stamp in neither table stands down as now, with the box once per version.
- A stand down line names the build stamp and says it is not a build whose patch spots the mod knows, in place of naming 0.10.1.

## Out of scope

- The offline port command that finds patch spots in a new exe by itself, which stays a later piece of TODO-005. These spots were found by their bytes with a one off search over the exe.

## Decisions

- Both builds stay supported, since a player can hold 0.10.1 through Steam's beta branches or a backup, and a table per build costs nothing at run time.
- Only code addresses and the bytes they hold differ per build. Structure offsets move into the table only once a build changes one.

## Proof

- `brain gates` green, with tests that every build with patch spots is a known build under the same name, and that 0.10.2's stamp names it.
- The owner's development launch on 0.10.2 shows the header naming 0.10.2+release.122, the hang guard installed, the pools read every 10 s, free roam left and the game quit with the exit summary written, and no message box.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The tests | | agent | done |
| 2 | The table per build in acevo-sys and the hooks reading it | | agent | done |
| 3 | 0.10.2 added to the known builds | | agent | done |
| 4 | The docs | | agent | done |
| 5 | The gates green | | agent | done |
| 6 | The owner's launch | | agent | done |

