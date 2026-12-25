---
name: BUG-037-distant-trees-look-washed-out
kind: bug
description: the owner sees far trees with a pale, whitish blur over them, which is not looked into yet
updated: 2026-12-25
links: [bugs/BUG-032-light-and-shadow-on-trees-and-houses-change-in-steps-as-one-comes-closer.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-25
---

## Problem

The owner on 2026-12-25 at 19:29, after a pass of the short replay without the fade of BUILD-041. "and alsom i can see the blur this time. On distant treees, its whitewasing them. Can we do something about that? (not pure white, but still, you can notice)".

## Evidence

- None of his places is marked yet. `logs/solid-2-without-20261225/far-trees.png` has six pictures of the pass with far trees in them.
- Three things could do it and none is checked, the haze the game puts over what is far, the way the flat picture of a tree is lit against the tree itself, and DLSS mixing leaves with the sky.

## Cause

Not known.

## Fix

None yet.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The place in a picture, marked by the owner | | agent | pending |
| 2 | Which of the three it is | | agent | pending |

