---
name: BUILD-030-pictures-of-the-menu-leave-the-texture-pool-once-the-drive-begins
kind: build-spec
description: the car selection leaves 278 MB of pictures in the texture pool, and the plan waits for a launch that shows what keeps them
updated: 2026-12-24
links: [bugs/BUG-022-the-car-selection-page-keeps-280-mb-of-texture-memory-for-the-rest-of-the-session.md, docs/systems/ui-engine.md, docs/systems/directstorage-and-video-memory.md]
author: ecstra
editor: ecstra
status: draft
branch: feat/menu-pictures-go-while-driving
born: 2026-12-24
---

## Changes

- 2026-12-24, 22:20. Back to a draft before any code, since the cause under Decisions is wrong. The engine drops unused pictures past 32 MB by itself, the game calls the clearing in two places, and the function meant here is the sixth of the table and not the seventh. In the snapshot of 2026-12-22 the engine had no unused picture at all, so the clearing would have freed nothing. The 36 MB of that snapshot were pictures of the menu page still on the screen while the drive loaded, and no leftovers.
- What keeps the car pictures is measured first, BUG-022. Behaviour, Edge cases, Decisions and Proof below are written anew from what it shows.

## Goal

Opening the car selection for a second costs 278 MB of the texture pool until the game is quit, BUG-022. After this the pictures are gone by the time a drive begins, and their room goes to the world.

## Behaviour

- As the page of a drive or of a replay is loaded, `hud.html` or `replay.html`, the mod notes it. Two seconds later it has the menu's engine drop every picture no page uses any more, once.
- The engine tells the game of each picture that goes, and the game frees its texture as it does with any other.
- Pictures the drive itself shows, the small map and the car's displays, are in use and stay.
- Back in the menu each page loads its pictures again, from the disk, as it does the first time.
- One log line at the first drive says how much room came back. The summary at exit says how often it was done.

## Edge cases

- The pause menu and back. `hud.html` is loaded again, so the pictures of the pause menu go two seconds later. A second pause loads them again.
- A drive that begins and ends within two seconds. Nothing is dropped, and the next one does it.
- The menu, the garage and the car selection. Nothing is dropped there, so pages open as fast as today.
- A picture asked for at the moment of the clearing. It is in use or on its way, and the engine drops only unused ones.
- A deleted texture that a shader still names. Its entry reads black since BUILD-023, so the card does not fault.
- 6 to 24 GB, NVIDIA, AMD, Intel and any resolution. The pictures have one size everywhere, and every card has at most 1,433 MB of textures.
- Proton. No call into Windows is added.
- A game build or a menu engine whose bytes differ. Nothing is done, with one line that says why.
- The game's pages get other names in an update. Nothing is dropped, and the summary says it was done 0 times.

## Out of scope

- Loading the car pictures only as one scrolls to them. The page would open faster, and it needs a change to the game's own pages.
- The displays inside the car.

## Decisions

- **Is this the best method?** The cause was read on 2026-12-24 from the game's pages, its exe and the engine's documentation.
  - The list of the car selection gives each of its 278 models a picture of 1 MB, 12 frames after it is filled, `components.js`. That is the 278 MB of BUG-022.
  - The engine is Coherent Gameface. Its `System::ClearCachedUnusedImages` "Removes all unused images (raster and svg) from internal caches", and "Images must be unused (orphaned) for them to be cleared". That they stay without it was wrong, see Changes.
  - The game keeps the engine's `System` at `+0xF8` of its interface object, made at `0xE7A5D7`. It does call that function, at `0xE826D6` and `0xE8016C`.
  - The game has what is needed for a picture that goes, `Gameface OnUserTextureDestroyed` at `0xE5F2F0`.
- Doing it at every page was weighed. Going back and forth in the menu would load the same pictures over and over, and the pages would show empty places for a moment.
- Doing it when the pool runs short was weighed. It would come in the middle of a drive, where a frame that takes longer shows.
- Freeing the textures from the game's side was weighed. The engine would go on naming textures that are gone.
- Making the pictures smaller was weighed. They would look worse on the page that shows them, and still stay.
- **The weakest point** is that the cause comes from reading. The pictures that stay fit what the documentation says of unused ones, and no launch has shown them go at that call yet. Nor has anybody seen the game free 278 pictures at once. The clearing runs right after the engine's own step of a frame, `0xE6FEB3`, on the thread that alone uses the engine, which its documentation asks for. The proof looks at the longest frame around it.

## Proof

- Tests of when it is due, and of the pages that count by their addresses.
- A test of the stub at the engine's step, that it still runs the step and gets the engine's object.
- `brain gates` green.
- A launch by the owner. The car selection first, then free roam. The pool's use falls by some 300 MB two seconds after the drive begins, no frame there takes longer than 50 ms, and the menu, the small map and the car's displays look as before after the drive.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | pending |
| 2 | The places in the game and the engine, with their bytes | | agent | pending |
| 3 | When it is due, with its tests | | agent | pending |
| 4 | The hook and the log lines | | agent | pending |
| 5 | The docs and BUG-022 | | agent | pending |
| 6 | The gates green | | agent | pending |
| 7 | The owner's launch | | agent | pending |

