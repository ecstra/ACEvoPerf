---
name: the-exe-calls-through-jump-thunks
kind: memory
description: static callers of a game function are the E8 calls to its E9 thunk, since the exe is linked incrementally
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
type: project
---

The game's exe is linked incrementally, so nearly every direct call lands on a five byte `E9` jump
thunk first. On 0.9.1, 355,594 thunks sat in the first 1.7 MB of `.text` and 476,036 call sites went
through them.

So the static callers of a function are the `E8` calls to its `E9` thunk, not calls to the function
itself. On 0.9.1 the camera cut call at `0x1D85A9A` was `e8` into the thunk at `0x3C88F`, which jumps
to the streamer's deadline setter at `0x1F2C380`.

Apply it to every caller search, signature scan and call site patch. Find the thunk that jumps to the
target first, then the calls to the thunk. Recheck the thunk table on each new build.

