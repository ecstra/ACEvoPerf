---
name: BUILD-011-tell-the-player-once-when-the-game-version-is-unsupported
kind: build-spec
description: on a game version the mod does not know, one message box tells the player once that ACEvoPerf is off and the game runs normally, with the releases page
updated: 2026-12-17
links: [todos/TODO-005-keep-the-mod-working-through-game-updates-such-as-0-10-2.md, decisions/DEC-007-acevoperf-replaces-the-game-s-slow-parts-with-its-own-sodium-style.md, docs/research/staying-working-across-game-updates.md]
author: ecstra
editor: ecstra
status: acked
branch: feat/unsupported-version-message
born: 2026-12-17
---

## Goal

DEC-007 accepts that the mod stands down on a game version it does not know, as long as the player is told so plainly. Today only the log says it. 0.10.2 came out on 2026-12-17 and the mod does not know it, so this is the first case (TODO-005). The owner chose the GitHub releases page as the link.

## Behaviour

- On a game version whose exe stamp the mod does not know, every patching feature stands down on its own as now, DirectStorage keeps passing through, and the log's header says so as now.
- The first launch on a stamp the mod has not told the player about shows one Windows message box titled `ACEvoPerf`, reading that ACEvoPerf is off on this game version, naming it, that the game runs normally without it, and that an update for this version will follow at `https://github.com/ecstra/ACEvoPerf/releases`.
- The version is the one the exe carries in its own text, such as `0.10.2` from `0.10.2+release.122`. Where it cannot be found, the box names the exe stamp.
- The box comes from a thread of the mod's own, so the game's call returns at once and the game never waits on it. The mod never goes online for it.
- The mod remembers each stamp it told the player about in `%LOCALAPPDATA%\ACEvoPerf\unsupported_versions.txt`, one stamp a line, so a later launch on the same version shows no box. The log says each launch whether the box was shown or had been shown before.
- A known game version shows no box, in player and development builds alike.

## Edge cases

- Where `LOCALAPPDATA` is not set or the file cannot be written, the box still shows, the log says it could not be remembered, and the next launch shows it again.
- A remembered file with lines that are not stamps reads those lines as nothing and keeps the rest.
- An exe whose stamp cannot be read shows no box, since the mod cannot tell one version from another, and the header's line says why.
- The version text is searched in the exe file in pieces on the box's thread, never read whole into memory, and a match split across two pieces is still found.
- Under Proton the box comes through Wine's own message box, untested on the reference machine.

## Out of scope

- Making the mod work on 0.10.2, which is the next branch.
- The offline port command, an in game overlay, and any update check over the network.

## Decisions

- A message box, since a Windows toast stays hidden while a game runs full screen, as `docs/research/staying-working-across-game-updates.md` says. Once per version, since a box at every launch nags.
- The remembered file sits beside the development build's files under `LOCALAPPDATA`, since the game folder holds nothing of the mod's but its log.
- The branch is cut from `feat/gpu-step-timing` rather than from `0.5`, so the owner's one launch on 0.10.2 proves both, and it merges after that branch.

## Proof

- `brain gates` green, with tests on the message's text with and without a version, finding the version in an exe's bytes across a piece boundary, and reading and adding to the remembered stamps.
- The owner's launch on 0.10.2 shows the box once over the game, the log says it was shown, and a second launch shows no box and says it was shown before.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The message, the version search and the remembered stamps in acevo-core | | agent | pending |
| 2 | The message box in acevo-hook | | agent | pending |
| 3 | The box's thread and its log lines in the entry crate | | agent | pending |
| 4 | The docs | | agent | pending |
| 5 | The gates green | | agent | pending |
| 6 | The owner's launches | | agent | pending |

