---
name: BUG-019-the-ground-is-drawn-with-another-object-s-texture-number-for-a-moment
kind: bug
description: right after a jump the ground's shader read a small texture that was never the ground's and had been deleted, which no longer crashes the card and may show as a black or wrong patch
updated: 2026-12-24
links: [bugs/BUG-015-the-graphics-card-faults-while-the-game-drops-a-lot-at-once-and-the-game-ends.md, bugs/BUG-017-things-show-in-the-wrong-place-and-shape-after-a-jump-then-pop-right.md, docs/systems/texture-numbers.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-24
---

## Problem

Three frames after a jump in a free roam replay the ground's shader looked for a ground material's roughness texture and got the number of another object's, a small one that was deleted by then. That crashed the graphics card, BUG-015, until BUILD-023 had the deleted ones read as black. How the ground comes to such a number is not known, and it may be behind the things that show in the wrong place and shape after a jump, BUG-017.

## Evidence

- The crash dump of 2026-12-23, session `jump-3-crash-dump-20261223`, which BUG-015 reads. One dump, so it is seen once for sure.
- Before the fix the card faulted about once in 57 jumps, 2026-12-23. The other faults left no dump, so whether all were this one is open.
- 2026-12-24, sessions `entries-1-alone-20261224`, `entries-2-all-20261224` and `entries-3-drive-20261224`. A development build held the ground's 35 materials against the deleted textures, on one frame in eight in the first and on every frame in the other two, some 94,000 frames. No number of theirs ever changed in the game's own memory, no texture was deleted while the ground was drawn with it, and nothing was written over their values through the call all materials use.
- So the numbers are right in the game's memory, and most likely go wrong on the card's side. The watch cannot see that side.
- The owner saw no black patch in the two jump tests with the fix that was not sky through ground that had not loaded.

## Leads

- The card reads a material's values through an entry of their own, which could be stale as a texture's was. The mod does not empty those.
- The memory all materials share is handed out again one frame sooner than everything else, `0x20AABA0`. It read as safe on 2026-12-23, on the ground that everything goes through one queue in order.
- The ground's shader picks the entry of a material's values by a number that differs from pixel to pixel and does not say so to the card, where it does say so for textures. The rules of Direct3D 12 leave open what the card then reads.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | A test build that lets the card itself note a wrong number, or a picture of the frames after a jump | | agent | pending |
| 2 | The cause, then a fix spec or a note that it is the game's to fix | | agent | pending |
