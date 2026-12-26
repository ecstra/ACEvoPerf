---
name: project
kind: rule
description: the project's own rules, which every agent loads as a system instruction
updated: 2026-12-26
links: []
author: ecstra
editor: ecstra
---

# Project rules

ACEvoPerf is a performance mod for Assetto Corsa EVO 0.10, a Rust `dstorage.dll` that loads into the game, plus command line tools. This repository is its Rust rewrite.

- The work of a version collects on its version branch in the ACEvoPerf repository on GitHub, `0.5` now, cut from `main` when the owner names the version. Branches are cut from the version branch and merge back into it by fast forward on the owner's word, without a PR unless the owner asks for one. A merged branch is deleted locally and on GitHub. The version branch merges into `main` at its release, with its tag. While a version branch is open, a clone keeps no local `main` and points origin's default at the version branch with `git remote set-head origin 0.5`, so the mutants gate diffs a branch from the version branch and not from the old `main`. Its diff is then taken from `origin/0.5`, so the version branch is pushed after each merge.
- Before anything is built, its build spec answers the question "Is this the best method?" under Decisions. It names the root cause as read from the game's own code or measured, the other ways weighed and why each loses, and the weakest point of the way chosen with how it was checked. A patch over a symptom is never the answer, and a better way found later replaces the plan.
- Every fix works across all of these, by the owner's word of 2026-12-26, never tuned to the reference laptop alone. All settings of the game, all processors, all cards of NVIDIA, AMD and Intel with any amount of video memory, any amount of RAM, Windows and Linux through Proton, a normal screen and VR, every resolution, and with or without DLSS, DLAA or any other upscaler. In every mode, free roam, multiplayer, races, replays and the garage, on every track, at night and in rain. On ultrawide and triple screens, with HDR, a frame cap or frame generation. Beside overlays and other mods, from a slow disk, and through a session of several hours. After an update of the game the mod switches itself off cleanly and never crashes it. Its build spec goes through this list under Edge cases and says for each line how the fix does its work there, and under Proof what of that was tried and what only a player's machine can show. A fix that leaves one of them out is not done, and one that would only ever serve a part of them is not built.
- Standing down is the safety net and never the plan. Where a fix meets a machine it does not know it gives way by itself, with one log line that says why.
- Commit messages open with `added:`, `fixed:`, `improved:`, `updated:` or `removed:`.
- A change to the mod is proven by a game launch the owner makes, with the mod's log showing the changed behaviour. A tool change runs against the real package or settings file.
- The game folder is only ever the `ACEVO_GAME_DIR` environment variable or an explicit option, never a path written into code, scripts or docs. No path or log line the mod writes carries a user name.
- Installing is copying the release zip's files into the game folder with the game closed, never a script.
- Runtime output, the mod's logs and CSVs and the game's own logs, is never committed, and a game log names the player's Steam account. Sessions live in `logs/<session>/`, which git ignores, and what they show is written up under `.agents/docs/research/`.
- `README.md`, `CHANGELOG.md` and the readme in the zip are for players who have never seen the code, in short plain lines without internals or measurements. A changelog line names one symptom a player saw, even when one fix cured several.
- Areas used by the trackers: `foundation`, `streaming`, `memory`, `loading`, `render`, `dlss`, `ui`, `stability`, `tooling`, `release`, `docs`.
