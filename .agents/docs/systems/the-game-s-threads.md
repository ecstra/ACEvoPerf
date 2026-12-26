---
name: the-game-s-threads
kind: doc
description: how the game splits the processor among drawing, physics and loading, how jobs and passes are handed out, when the card gets a frame's work, and what the mod changes in each
updated: 2026-12-26
links: [build-specs/BUILD-047-the-game-s-own-thread-no-longer-caps-a-drive.md, bugs/BUG-038-the-card-waits-longer-for-the-processor-in-a-drive-than-it-did-a-day-ago.md, docs/systems/physics-and-the-frame.md]
author: ecstra
editor: ecstra
---

Read on 2026-12-26 from the 0.10.2 exe, stamp `0x6B22C5E3`, and measured in the launch `logs/small-1-20261226/`. RVAs from the exe's base.

## A frame

- One thread, `GameThread`, runs the frame loop `0x79D200`. It waits for the card at the top, updates the world, `0x9E40E0` and `0x9CEC90`, then draws, `0x8FD650`. All command lists of a frame go to the card in one call at the end.
- So the card has no work of a frame before that thread is done with it. In a drive that was 14.1 ms behind the frame's top, and the thread needed 13.8 ms on 2025-12-25. In a replay it needs 11, since there is no physics, no traffic and no mirror. The card's own work was 13.5 ms and goes on beside it, so the longer of the two makes the frame.
- Of 15.6 ms the thread spent some 3.6 in the graphics driver and Direct3D, 3.3 in recording, culling and the renderer, 1.5 asking for jobs in a loop, 1.6 asleep and the rest in the game's own update, `logs/tools/prof.py`.

## The groups of threads

- The game has three groups, `Render Worker`, `Physics Worker` and `Resource Manager Worker`. `0xEF5520` sizes them once at the start, before the mod is loaded, and the game's log says so in `Threads - Render: 5 - Physics: 6 - Loading: 3`.
- Each starts with 2. For every logical processor from the ninth on, its number less 8 is taken modulo 5. At 0 and 2 the physics gets one, at 1 and 3 the drawing, at 4 the loading.
- None is tied to a processor. The lists hold a mask for each thread, all bits set, at `+0x48` for the drawing, `+0x60` for the physics and `+0x78` for the loading.
- While it loads the game lends threads out, `0x7E64F0`, down to one for drawing, and `0x7DF730` gives them back. Both end a group's threads and start it anew with another list, `0x2A94E50`, on the frame loop's thread. Jobs that wait stay in the queue.
- In a drive each of the 5 that draw took 45 percent of a core, the 3 that load 27 and the 6 of the physics 1.

## Jobs

- A group has one queue, a ring at `+0x120`, behind one lock at `+0x24` that goes round until it is free, `0x2A94680`. `0x2A95BB0` puts a job in and wakes one thread.
- `0x2A96200` waits for a number of jobs and takes others from the queue meanwhile, so the frame loop's thread does its share of the drawing.
- The threads of a group stand at `+0x148`, 16 bytes each. The drawing group is `0x1020` into the renderer.

## The cut of a pass

- `0x1FEC930` records a pass. With 512 draws or more it is cut into one piece for each 256, 4 at most, `0x1FEE0BE`. Each piece is a job with a command list of its own, the ones named `drawcallChunk`.
- The renderer makes 48 such lists for each of two frames, `0x1FD64F3`, and counts the ones taken at `+0x138`. A frame of a drive took 21 pieces at most. A pass that finds too few left is recorded in one.
- **The 4 cannot be raised.** Each pass has a record of `0x368` bytes in the list at `+0x1A0` of the renderer. Each piece writes its counts into it at `0xE0` and `0x60` more for each, `0x1FEE31F`. The fifth lands on the pass's totals at `+0x260` and the sixth on its name at `+0x2C0`. With 8 pieces the name's pointer was gone within half a minute and the game ended as it gave the pass a new one, `logs/crash-cut-1-20261226`.

## What the mod does

Since BUILD-047.

- `acevo-draw-threads`, through `draw_threads` in `acevo-hook`, stands where the frame loop asks for the drawing group, `0x79EC20`. Where the group has the game's own number, it starts it anew with half the logical processors and two more, 12 at most. It leaves a group that is lent out alone. Nothing in the renderer is sized by the number of those threads, `logs/tools/perthread.py`, and the game itself gives 12 on a processor with 32.
- `acevo-physics-rest`, through `physics_wait`, stands where the physics' loop reads the clock, `0x158F5A3`, and has the thread sleep while its step is not due. `docs/systems/physics-and-the-frame.md` has the loop.
