---
name: BUILD-020-the-ground-asks-for-room-before-it-loads-so-the-texture-pool-no-longer-jams
kind: build-spec
description: the free roam ground loads its finest heights only once the texture streamer has made room for them, and a load that waits on a full pool for long gives up, so no loading screen or drive hangs on it
updated: 2026-12-22
links: [bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md, bugs/BUG-011-a-car-reset-in-free-roam-can-leave-the-loading-screen-up-for-good.md, docs/systems/texture-streamer.md]
author: ecstra
editor: ecstra
status: closed
branch: fix/texture-loads-that-wait-forever
born: 2026-12-22
done: 2026-12-22
---

## Goal

In free roam the texture pool runs over each time the car comes near another square of the ground. Loads then wait on each other, textures go blurry, and at worst the loading screen never ends or the game stands still on leaving. After this the ground waits for its room while everything else goes on, and no wait lasts for good.

## Behaviour

- The ground of free roam is cut into squares of 2,048 m, each with a height and a picture texture. When a square asks for a finer level, the mod compares the tiles that level needs with the tiles the pool has free.
- Where they fit with 256 tiles to spare, the load starts as it does today. The spare ones are for the small loads that come in all the time while driving.
- Where they do not, the load is held back for that frame and the square keeps the level it has. The game asks again on every frame by itself, so the load starts on the first frame it fits.
- While a square is held back, the texture streamer keeps the tiles it needs out of its next share, on top of its own margin of 1,024. So it lets go of the textures it ranks lowest, as it does today once the pool has run over, and the room is there within about 3 s.
- Once the square has loaded, or no longer asks, the margin is 1,024 tiles again.
- A load for a finer level that still finds the pool full for 5 s in a row is cancelled. The texture keeps the level it has, and the game asks again.
- A texture's very first load is cancelled only after 20 s of a full pool in a row, since the game does not ask again for each of those.
- Today's rule stays, where frames stop for 10 s and the window reads as hung, and cancels every wait.
- One log line says the ground asks first, or why not. The summary at exit says how often a square was held back, the longest time, and how many waits were cancelled.

## Edge cases

- Two or more squares ask at once, at a corner. Their needs add up in the streamer's margin, and each starts as soon as its own fits.
- The pool can never make the room, since the streamer has too little to let go of. After 10 s nothing is kept free for that square any more, so the other textures get their share back. It stays at its coarser level until the room is there by itself or the car has been away, and nothing jams. One log line says so once.
- A first load of a square, which is small, 14 tiles. It is never held back.
- A track with no such ground. Nothing is asked and nothing changes.
- A new world, a graphics change or a restart of the renderer while a square is held back. The need is counted anew each frame, so nothing of it stays.
- The game drops a square's level. That goes on as today.
- A game build whose places or bytes differ. Nothing is changed, with one line.
- Proton. The same code runs there, and no call into Windows is added.

## Out of scope

- Loading only the part of a square the car is near. That is the first piece of the video memory step and would bring back up to about 200 MB.
- A bigger texture pool, the small mesh buffers and what the streamer ranks first.
- The small map that flashes as the car starts, and the white window at launch.

## Decisions

- **Is this the best method?** The cause, read from the exe and seen in every full stretch of the owner's drive of 21:51, is a load of 1,156 tiles that starts without a look at the pool, where 1,024 are kept free. Asking first takes the cause away. The streamer already knows how to make room, it only learns of the need too late, after the pool has run over and the loads block each other.
- Loading only the tiles near the car goes deeper, since then the need itself is gone. It has to map, read and place single tiles by the mod's own hand, and a tile that comes late tears a hole in the ground. It is the next step, and this one is what keeps the game going under it, on cards where the pool is small above all.
- A bigger fixed margin was weighed. 1,156 tiles in place of 1,024 is one constant and covers one square, not two, and costs textures 8 MB in every moment of every track.
- Cancelling every wait after some seconds alone was weighed, and is the wrong cure alone. The four loads stuck in the snapshot were all first loads, and a texture whose first load is cancelled may never be asked for again. So cancelling is the net under the fix, and first loads get the most time.
- The jam of 20:06, where the streamer made no room for a minute, is not explained to the last. It started with a full pool, which this prevents, and the net ends it after 5 s.
- **The weakest point:** the ground near the car stays at one texel a metre in place of half a metre for up to about 3 s as another square comes near. Today it does so as well while the pool is full. The owner's drive shows whether it can be seen.

## Proof

- Tests of the rule, for a level that fits, one that does not, two squares at once, a first load, a pool that can never make room, and the waits at 5 and at 20 s.
- `brain gates` green.
- The owner's drive over many roads, with `acevo_streamer.csv`. No full stretch starts with the ground, where the drive of 21:51 had twelve full stretches in seven minutes.
- A car reset, leaving free roam and loading it again, with no wait past 5 s in the log.
- By eye, no hole in the ground and no step where squares meet.

## Changes

- 2026-12-22, while building. A square whose room never comes would have kept 72 MB from the other textures for good, so what is kept for it ends after 10 s. Edge cases says so now.
- 2026-12-22, while building. The 256 tiles to spare were not in the plan. Without them a square would take the last free tile and the small loads beside it would wait again.

- 2026-12-22, the first drive, session `verify-6-room-20261222`, a development build of b42306f. It ended after 2 min 45 s of free roam in a graphics card crash, which the owner puts down to the undervolt. The driver named an MMU fault on GPC 1, SM 1, where it had named three such faults since August. The card stopped in a direct draw of the main pass, and the streamer had 9 textures fewer at its next pass. So the mod is not ruled out until a drive on stock clocks is clean.
- The same drive showed the ground being held back twice, at 22:29:37 and 22:30:27, for about three seconds each. The pool never had fewer than 363 tiles free and no load waited, where the drive of 21:51 had it full in 106 samples. The car reset and the second visit were not reached.
- 2026-12-22, the second drive, session `verify-7-room-stock-20261222`, the same build with the card's core back at 1,747 MHz and its memory still 300 MHz over stock. Seven minutes with a car reset, the way out to the menu and a second visit to free roam, and no crash. The ground waited for room 6 times, 4.7 s at the longest. The pool never had fewer than 231 tiles free, no load waited and none gave up. Free roam ran at 66 fps on both visits. The safety net has not had to act in the game yet, so only its tests prove it.

- 2026-12-23, the graphics card fault of the first drive came again in a replay, with the core at its usual limit. So the undervolt is no longer the likely cause, and BUG-015 holds what is known.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The tests of the rule | | agent | done |
| 2 | The places in the game for 0.10.2, the ground's two loads and the streamer's margin | | agent | done |
| 3 | The rule and the feature's log lines | | agent | done |
| 4 | The wait that gives up, in the tile wait feature | | agent | done |
| 5 | The docs, BUG-002 and BUG-011 | | agent | done |
| 6 | The gates green | | agent | done |
| 7 | The owner's drive | | agent | done |

