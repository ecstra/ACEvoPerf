---
name: TODO-019-every-fix-says-what-kind-it-is-and-how-to-tell-that-the-game-no-longer-needs-it
kind: todo
description: each part of the mod is sorted into repairs of the game, video memory, quality of life or a faster part of our own, with the check that shows Kunos fixed it, so it can be taken out or adapted cleanly
updated: 2026-12-24
links: [decisions/DEC-007-acevoperf-replaces-the-game-s-slow-parts-with-its-own-sodium-style.md, todos/TODO-009-acevo-tools-finds-a-new-build-s-patch-spots-by-their-anchors.md]
author: ecstra
editor: ecstra
status: open
by: owner
area: foundation
born: 2026-12-24
---

## What

The owner on 2026-12-24 at 17:34, "We really have to seperate quick-fixes, QoL fixes, 6GB Vram fixes and the longterm fixes since all of them might be getting mix mashed together? or is that already done? That way we can just remove the ones that somehow Kunos added to the game themselves (or adapt cleanly)?"

- Every fix is a crate of its own, checks the game's bytes on its own and can be left out on its own in a development build.
- Nothing says which kind a fix is, nor how to tell on a new game version that it is no longer needed.
- `acevo-ground` holds two kinds in one crate, the hidden ground that is not drawn, for the frame rate, and the ground in parts, for the video memory.
- The low half of each fix lies in `acevo-hook` and `acevo-sys`, so taking one out means its crate, its line in the entry crate, its module and its places.

## Done when

- One table names every fix with its kind, the fault it is there for and the check that shows whether a game version still has that fault.
- `acevo-ground` is two crates.
- The list of steps for taking a fix out is written down and tried once on a throwaway branch.
