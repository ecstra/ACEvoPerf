---
name: TODO-014-the-drive-that-verifies-every-fix-before-anything-merges
kind: todo
description: one session with the new version and one with the old at the same spots, so each of the fixes is proven or sent back before the branches merge
updated: 2026-12-22
links: [build-specs/BUILD-014-keep-the-texture-pool-through-a-graphics-change.md, build-specs/BUILD-015-give-back-the-video-memory-directstorage-keeps-for-decompression.md, build-specs/BUILD-016-our-own-culling-shader-stops-drawing-hidden-objects.md, build-specs/BUILD-017-hidden-ground-is-no-longer-drawn.md, build-specs/BUILD-018-keep-the-texture-pool-without-freeing-the-old-renderer-early.md]
author: ecstra
editor: ecstra
status: open
by: owner
area: tooling
born: 2026-12-22
---

## What

The owner asked on 2026-12-22, "should we not verify our current fixes? Are we proceeding properly?" Nothing new is built until this is done, apart from the cockpit fix below.

| Fix | Proven so far | Still to see |
|---|---|---|
| Texture pool after a graphics change | No hang in three switches, the pool kept through 13 changes | Textures as sharp as before a change, by eye, right after a load |
| 260 MB given back | The memory is free, no fault seen | Loads no slower, 26.3, 33.0 and 23.7 s against 24.5 with the old version |
| Hidden objects | At most 7 texels lost in six captures at speed | No popping by eye, the distant grass above all, and no loss of speed in the cockpit |
| Hidden ground | No hole seen in one drive | Hills and fast looks around, since the bench cannot test it |
| All together | 53 to 71 fps in one free roam drive | The same on the Nürburgring, in the cockpit and in a replay |

1. The cockpit first, where our shader seemed to cost 3 ms more than the game's. Done on 2026-12-22, more than half a millisecond faster than the game's now at any speed, and 0.4 ms slower for the one frame after a hitch.
2. Then one launch with the new version, one without the hidden objects fix for the grass, and one with the old version, at the same spots, with the numbered steps in chat.
3. Each fix then merges on the owner's word or goes back.

## Why

Six branches stand on each other and none is merged. A fault found late in the lowest one has to be put right through all of them.

## Done when

Every line of the table is proven or filed as a bug, and the owner has said which branches merge.
