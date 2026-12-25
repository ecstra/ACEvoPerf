---
name: BUILD-039-the-game-cleans-up-without-holding-a-frame-or-the-physics
kind: build-spec
description: old textures and buffers go back to the card a few at a time, solid shapes the physics is done with are deleted on a thread of the mod's own, and test builds name who holds the driver's lock and which jobs come late
updated: 2026-12-25
links: [bugs/BUG-034-the-picture-halts-for-a-moment-while-driving.md, bugs/BUG-028-cars-and-houses-flash-in-other-places-more-often-after-a-graphics-change-and-at-low-frame-rates.md, docs/systems/physics-and-the-frame.md, docs/systems/directstorage-and-video-memory.md]
author: ecstra
editor: ecstra
status: closed
branch: fix/things-that-jump-out-of-place
born: 2026-12-25
done: 2026-12-25
---

## Goal

While driving, about once a second the game gives back all the textures and buffers it no longer needs in one frame, which then takes up to 46 ms. Once or twice a minute the physics deletes thousands of solid shapes in one step and stands still for 14 to 22 ms. After this neither holds anything up. Two more causes of long frames, a lock in the driver and jobs that come late, get names in the next drive.

## Behaviour

- **Card memory.** As a frame starts, the game gives back what the card is done with. The mod keeps those textures and buffers in a line and gives back the oldest until 1 ms of the frame is spent, at least one and at least a thirtieth of the line.
- Where more than 128 MB wait in the line, the oldest go at once until no more than that wait.
- Where the game empties everything, as before a graphics change and at the end, the whole line goes first.
- **Solid shapes.** Shapes the physics has already taken out of its world are deleted on a thread of the mod's own, in the order they came.
- The summary says how many textures and buffers were given back and the longest a frame spent on it, and how many groups of shapes were deleted aside and the longest one took.
- **In development builds** a look at the game's or the physics' thread that finds it waiting for a lock of Windows' also looks at the thread that holds the lock. Once a frame has gone on for 4 ms longer than usual, every worker of the game is looked at as well. Both go into `acevo_stalls.csv` under the thread's own name.

## Edge cases

- **A world that ends or a race that loads.** Hundreds of MB come at once. All above 128 MB goes in that frame as today, so the next world finds the room.
- A graphics change or a new size of the window. The line is emptied before the game goes on, since it waits for the card and expects nothing left.
- A new renderer while something of the old one still waits, which no path read so far does. It is left alone and never touched, with one line in the log, since what it belonged to is gone.
- One buffer that takes over 1 ms by itself. It has a frame alone.
- No frames, as in a window put away. Nothing is given back until the next one, and nothing new comes either.
- A shape that is still in the physics' world. It is deleted right there as today.
- The mod's thread is behind, or did not start. 1,024 groups may wait, and what comes beyond is deleted by the game as today.
- The game quits while shapes wait. They end with the process.
- A lock whose holder is gone by the time it is looked at. The row is left out.
- **NVIDIA, AMD and Intel, 6 to 24 GB, any resolution.** What giving back costs is the driver's, and 1 ms holds on each. 128 MB is 2 of 100 of the smallest card. At a low frame rate fewer frames share the work and each still spends no more. The shapes are the processor's alone.
- A game build whose bytes differ. Each part stands down by itself with one line.

## Out of scope

- The lock in the driver and the late jobs themselves. They get a fix once they have a name.
- The second list the game empties beside this one, `0x206D100`. No look found the thread in it.
- That the game makes a texture anew to give it another size, which is why so many are given back.
- The wait for a lock in the three steps of the physics right after a pause.

## Decisions

- **Is this the best method?** Both causes are read from looks at the threads in the owner's drive and from the exe, BUG-034 and `docs/systems/physics-and-the-frame.md`. The game waits three frames before it gives something back, and a few more change nothing for it, since nobody holds it any more.
- Card memory on a thread of the mod's own was weighed. It would take all of the time off the game's thread. But each giving back takes a lock in the driver, and the game's own thread already waits up to 53 ms for one as it maps tiles. A thread that takes it over and over would add to that.
- The shapes a few at a time on the physics' thread were weighed. That needs the mod to walk the physics engine's own lists, and it costs some 30 steps a bit each. The game deletes them outside of the physics' own lock, each group owns all it deletes, and the one thing shared, a spare block of memory the engine keeps, is taken by an atomic exchange. So another thread may do it.
- Deleting nothing was weighed. The memory would grow for as long as one drives.
- **The weakest point** is what the driver does with a texture given back later than its neighbours in the list. The list holds no order the game relies on, since it is filled by several threads at once. The drive shows it.

## Proof

- Tests first. The rule over made up lines, a pass of 128 textures, a world of 4,000, one slow one, and none. The hook over made up textures and lists, a frame, a flush, a new renderer and a failing rule. The shapes over made up groups, one still in the world, a full line and the order. The recorder against a thread of its own that waits for a lock another one holds.
- `brain gates` green.
- One launch by the owner with the development build, the usual road by the Ringwerk there and back. No long frame has the thread at `0x206D091` for over 2 ms, no long step has it at `0x12AE28A`, and the rows name who holds the driver's lock.

## Changes

- 2026-12-25, 15:04, the owner's ack for all three parts, "Build all three".
- The pieces of models, BUILD-027, change the first five bytes of the function that gives a texture or buffer back. The first draft of the card memory's part held those bytes against the game's own, so it would have stood down in every launch. It looks at bytes further in now, and a test holds the two against each other.
- The recorder looks at a thread of the game by its number, reads the stack it is on from the thread's own block each time, since the game's workers change stacks as they change jobs, and never looks at itself.
- **A dry run** against a made up game with 13 workers, where one holds a lock for 50 ms that the frame waits for. All 17 looks after the first 10 ms named the right worker and the function it was in.
- The places of both fixes were held against the game's exe byte for byte outside of the game.
- **The owner's drive, 2026-12-25, 15:33 to 15:38**, `logs/cleaned-1-20261225`, a DLSS change in it. Both fixes went in and worked. No long step has the physics at `0x12AE28A`, and 973 groups were deleted aside, 2.4 ms for the longest. No frame spent over 2 ms on the giving back itself, and in 3 it waited for the driver's lock, which the rows name the holder of. All of it is in BUG-034.
- **The recorder took 17 GB of memory** in that drive. A worker that changes from one fiber to another has the lowest address of one stack beside the highest of the other for a moment. The recorder made room for all that lay between, 5.7 GB and then 11.4 and 6.4. Read a million times over, the two were mixed in 3 of 10,000. A stack of over 64 MB is no stack now, the game's are 1 MB, and a test holds that. Going through the threads for the workers takes up to 130 ms, in which steps of the physics went by that then looked like one long one. Those are left out now.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | done |
| 2 | Card memory in small parts, tests first | | agent | done |
| 3 | Shapes deleted aside, tests first | | agent | done |
| 4 | Who holds a lock and what the workers do, tests first | | agent | done |
| 5 | The docs and the gates green | | agent | done |
| 6 | The owner's drive | | agent | done |

