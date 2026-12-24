---
name: BUG-030-people-far-away-stand-still-and-jump-into-place-as-one-comes-closer
kind: bug
description: spectators on the bridge at the Ringwerk stand frozen from afar, then stand elsewhere and move once the car is near, in versions before and after the shared memory alike
updated: 2026-12-24
links: [build-specs/BUILD-031-people-and-other-models-that-bend-share-their-memory.md, todos/TODO-017-what-the-game-makes-and-deletes-about-30-times-a-frame-while-driving.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-24
---

## Problem

The owner on 2026-12-24 at 23:43, after a drive in free roam. "people on the bridge near ringwerks were not animated till i got closer (and they popped into place and started animation) but idk if it happened in the old version as well or not (I think it did, you can verify)."

## Evidence

- The usual replay drives under that bridge at 2:16. In four passes of it, `order-3-20261224`, `pieces-1-20261224`, `car-1-20261224` and `people-1-20261224`, the people on the bridge stand in the same spots and poses at 2:14, from afar. At 2:16 they stand and look differently in each pass, as people who walk about do. The first three are from before BUILD-031, so it is not the mod's sharing of their memory.
- The two views side by side are `bridge-far-four-passes.png` and `bridge-near-four-passes.png` in `logs/people-1-20261224/`.
- So the game seems to leave out the movement of people past some distance and to put them where they should be once it starts. Where it decides that has not been read, and the game without the mod has not been looked at.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Where the game decides that a person moves, and at what distance | | agent | pending |
| 2 | What moving them sooner costs, against the 80 fps | | agent | pending |
| 3 | A fix spec, or a line in `docs/research/tried-and-dropped.md` that says why not | | agent | pending |

