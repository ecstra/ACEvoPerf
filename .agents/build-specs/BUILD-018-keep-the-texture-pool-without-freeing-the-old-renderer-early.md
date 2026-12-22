---
name: BUILD-018-keep-the-texture-pool-without-freeing-the-old-renderer-early
kind: build-spec
description: the pool fix no longer has the game free its old renderer before the new one is built, and only corrects the game's count, so the pools keep their size and the graphics card no longer hangs when the monitor's resolution is put back
updated: 2026-12-22
links: [bugs/BUG-006-the-graphics-card-hangs-when-the-game-leaves-fullscreen-at-a-lower-resolution.md, build-specs/BUILD-014-keep-the-texture-pool-through-a-graphics-change.md, docs/systems/directstorage-and-video-memory.md]
author: ecstra
editor: ecstra
status: closed
branch: fix/the-freeze-after-leaving-fullscreen
born: 2026-12-22
done: 2026-12-22
---

## Goal

With BUILD-014 on, the graphics card hung on both tries when the game put the monitor's resolution back after 1280x720 fullscreen and Alt+Tab (BUG-006). With it off the same switch held seven times, three of them with more video memory in use. This keeps what BUILD-014 is for, a texture pool that a graphics change does not halve, and leaves the moment memory is freed to the game.

## Behaviour

- The mod frees nothing. The game empties its queue of memory, destroys its old renderer and builds the new one with no call of the mod's between them.
- Before each renderer is built the mod reads the game's remainder, the megabytes the game would size its pools from. The first sizing after that shows what the new renderer took, the reading less the sizing's own remainder, and the mod keeps that figure for the renderer.
- The remainder of the first sizing, at startup, is the yardstick. At a graphics change the mod answers that same remainder, less two things that truly need more, so the pools keep their size, shrink by just what does not fit and grow back up to their startup size.
- The first is what the new renderer takes beyond the smallest renderer so far.
- The second is what the loaded world holds beyond the 800 MB the game sets aside for it. The world is the yardstick less the reading before this renderer, less what the old renderer took beyond the smallest.
- The game does the rest itself, its shares, floors and caps, its rule to leave a size alone that differs by less than 100 MB, and its resize.
- One log line per change says the remainder the mod gave in place of the game's own, what the new renderer took and what the world holds of the reserve.

## Edge cases

- The first renderer at startup. Its sizing stays the game's own.
- A change at the menu with no world loaded. The startup remainder is answered.
- The world holds more than 800 MB. What is past the 800 comes off.
- Less is in use than at startup. The world counts as nothing, and the pools do not grow past their startup size.
- A jump to a resolution that needs more memory, and one back. The pools shrink by what the bigger renderer takes and then grow back.
- The remainder at startup cannot be read. The game's own sum stands for the session.
- The remainder cannot be read before a change or at its sizing. The game's own sum stands for that change and the next, since the next needs this renderer's figure, and the one after it is corrected again. Each has its log line.
- The game's remainder at the change is cut off at 0, as on a card where two renderers and the world do not fit. That reads as no reading, so the game's own sum stands, as without the mod.
- The remainder does not fall while a renderer is built, since something else was freed meanwhile. That reads as no reading too, so a renderer that seems to take nothing never becomes the smallest one.
- The meshes and the textures ask for the remainder one after the other. Both get the same answer, and the renderer's figure is taken once.
- A game build whose patch spots the mod does not hold, or bytes that differ. The fix stands down with one line.
- Proton. The same rule runs on the numbers the game itself uses there, and stays stated as untested.

## Out of scope

- Why the driver hangs over memory freed early, which sits below Direct3D.
- A pool that grows and shrinks while driving, the memory step of the plan `rust-rewrite-for-0-10`.

## Decisions

- **Is this the best method?** The owner agreed to it on 2026-12-22. The cause of the halved pool is the game's sum, which counts the old renderer and pays for the world twice. Correcting the sum fixes that cause, and it changes nothing about when memory is freed, which is where the suspect for the hang lies.
- Freeing early and working around the hang, by waiting before the monitor is switched or by hooking that call, loses, since nothing says what the driver waits for.
- Letting the game size its pools a second time once the old renderer is gone loses. It would shrink the pool and grow it again, and load the textures twice.
- Dropping the fix loses, since every graphics change would ruin the textures again.
- Two of BUILD-014's five patched calls go away, the queue's and the destroying's. The first building is the one at startup and every later one follows a destroyed renderer, since the game makes its renderer only through `0x8FC2D0`.
- Adding the old renderer's figure to the game's own remainder was the first idea and loses. The first renderer's figure holds about 300 MB that load beside it at startup and never leave, 956 MB against the 653 its freeing gave back. The sum would count them as free again and make the pools too big. Measured from the startup remainder they drop out, since they were in use then too. BUILD-014 had the same mistake in small, 3,235 MB where startup had 3,056.
- **The weakest point:** the first renderer's true size is not known, only a figure that is at most those 300 MB too high. A first change straight to a much bigger resolution so shrinks the pools by up to 120 MB each too little, which the next change puts right. On the reference machine no resolution goes past the startup one.
- The jump of about 650 MB in use during a change comes back, as in the game without the mod.
- Checked against the logs before the build. In `crash-test-1-20261222` the game counted 2,435 MB with 653 freed early, so 1,782 with the old renderer still there. In `crash-test-2-20261222`, where nothing was freed early, it counted 1,792 at the same change. The rule answers the startup remainder at every change of both crash sessions, so no pool would have been remade.

## Proof

- `brain gates` green, with a test for each line above.
- The owner's launch with a development build and all four fixes on. Three switches back from 1280x720 with a wait of 5 s and no hang, the pool within 100 MB of its startup size at each change in the game's own log, and textures as sharp after a change as before it.
- A hang in that launch points at the mesh budget, the one other thing no clean run had.

## Changes

- 2026-12-22, the owner's launch, session `crash-test-4-20261222`. Three switches back from 1280x720 and no hang. The renderer was remade 13 times and the game left its pool of 1,222 MB alone each time, its own figures between 1,154 and 1,222. During a change the use ran up to 5,265 MB against a budget of 5,076 for a moment, as the game does without the mod.
- The textures by eye are still open. The pool had filled up on the drive and the picture was blurry before the first change, BUG-002, so the owner could not compare. The shared drive with the Nürburgring takes that in, with a graphics change right after the load.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The tests | | agent | done |
| 2 | The hook with the building and the two readings only | | agent | done |
| 3 | The rule and the log lines | | agent | done |
| 4 | The docs, BUILD-014 and BUG-006 | | agent | done |
| 5 | The gates green | | agent | done |
| 6 | The owner's launch | | agent | done |

