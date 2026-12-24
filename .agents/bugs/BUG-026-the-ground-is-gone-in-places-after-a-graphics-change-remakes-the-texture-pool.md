---
name: BUG-026-the-ground-is-gone-in-places-after-a-graphics-change-remakes-the-texture-pool
kind: bug
description: a graphics change in free roam that makes the game rebuild its texture pool clears the blocks of ground the mod brought in, and the mod does not bring them in again
updated: 2026-12-24
links: [build-specs/BUILD-021-load-only-the-ground-near-the-car-so-the-texture-pool-has-room-for-sharp-textures.md, build-specs/BUILD-028-the-texture-pool-takes-what-the-card-has-left.md]
author: ecstra
editor: ecstra
status: fixed
severity: bug
area: streaming
reported: 2026-12-24
---

## Problem

The owner on 2026-12-24 at 19:56, in free roam, after changing DLSS from Ultra Quality to Quality and back. "back to ultra q took a while to change and it gobbled all my terrain...". His picture is `ground-gone.webp` in session `pool-fit-1-20261224`, with the ground missing right of the road and grass and signs standing over it.

## Evidence

- The second change remade the texture pool, `[Tile Pool] sized to 1570 MB` at 19:54:51. The first one kept it, and the ground stayed.
- The mod counted every piece of ground as there again from 19:54:57 on, and no line in its log says that blocks were late.
- While it remakes the pool the game maps every texture it streams to nothing, whole, `0x1EAF780` through `0x1EB1100`, and loads them again. The ground's heights are among them, and so the two finest levels the mod brings in by itself since BUILD-021 are cleared as well.

## Cause

The mod forgets its blocks only where the queue the game draws with is another one. A remade pool keeps the queue, so the mod takes its blocks to be there and never brings them in again. They read as nothing, and the ground at those places lies far below.

It is in the merged version too. There it takes a change that moves the pool by 100 MB or more, such as another resolution, while free roam is loaded.

## Fix

Built beside BUILD-028 and brought over alone on `fix/the-ground-after-a-new-texture-pool`, since that one is set aside. With it the old pool makes room for a new one first. The mod stands at the one call that makes a new pool, `0x1EB0880`, and counts them. The ground looks at that count before it answers the first question of a frame, so the first frame after a new pool already draws the coarser ground and the blocks come in again. No other code of the game takes a whole texture's tiles away, `0x1EB1100` has one caller and that one has the remaking alone. So no other case is left. Where the count cannot be had, the game loads its ground by itself. The commit is 2e92de3.

Proven on 2026-12-24, session `ground-after-20261224`. The way back from supersampling at 200 percent made a pool of 993 MB in place of 1,264 at 21:17:22, the log says at 21:17:26 that the ground comes in once more, and the owner says "It did not dissapear". At the 29 places both drives share it ran at 66.2 fps, where the version without the fix had 65.3 in `ground-before-20261224`, with 23.9 and 24.2 million cycles of the card a frame. So it costs nothing. Supersampling at 150 percent moved the pool by 82 MB, which is too little for a new one.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | A test of a remade pool, and the mod forgetting its blocks at one | | agent | done |
| 2 | A drive with a change that remakes the pool | | agent | done |

