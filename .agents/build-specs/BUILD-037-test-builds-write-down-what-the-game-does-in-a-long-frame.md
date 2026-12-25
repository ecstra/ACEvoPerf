---
name: BUILD-037-test-builds-write-down-what-the-game-does-in-a-long-frame
kind: build-spec
description: a recorder in development builds alone that keeps what the game's own thread was busy with whenever a frame takes far longer than its neighbours, to name what makes the world snap at the same places
updated: 2026-12-25
links: [bugs/BUG-028-cars-and-houses-flash-in-other-places-more-often-after-a-graphics-change-and-at-low-frame-rates.md, docs/ops/measuring.md]
author: ecstra
editor: ecstra
status: closed
branch: fix/things-that-jump-out-of-place
born: 2026-12-25
done: 2026-12-25
---

## Goal

While driving, the world snaps at the same places on the road in every drive. The game's own thread takes 30 to 55 ms for a frame there where 15 is usual, and nobody knows with what. After one launch with this the code that takes the time has a name, so the next spec can take the stall away.

## Behaviour

All of it is in development builds alone and changes nothing the game does.

- A thread of the mod's looks at the game's thread every 2 ms once a frame has gone on for 10 ms, and at the physics' once a step is 4 ms after the last. It keeps where the thread is and the calls that led there.
- Frames of the usual length are thrown away. One that takes over 8 ms longer than the middle of the last 31, and a step that comes over 5 ms late, is written to `acevo_stalls.csv` with its start, its length and the looks at both threads, each call by its file and its place in it. One frame in 500 is kept whatever its length, to hold the long ones against.
- The summary counts the long frames, the long steps and the looks, and says how long a thread was held for one on average and at most.

## Edge cases

- The game's thread waits for another one, for the card or for a lock. The looks show the wait and the calls that led to it. Which thread it waits for is a second step.
- The thread is held while it owns a lock of Windows' own. So while it stands still the mod only copies its registers and its stack into memory taken beforehand, and calls nothing else. The calls are worked out from the copy once it runs again.
- A stack deeper than 256 KB, or more than 64 calls. The path ends early.
- Code outside the exe, as in the driver or in DirectStorage. It gets the file's name and the place in it.
- A loading screen, a pause or a frame of over a second. It counts for nothing.
- A disk that is behind. The mod's own thread waits and misses looks, and no thread of the game waits.
- A game build whose bytes differ. The top of the frame is not found, nothing is recorded, with one line.

## Out of scope

- The fix. It gets a spec of its own once the code has a name.
- The leaps after a stall, which a gentler clock could spread. Tried on recorded drives, it trades one for the other.

## Decisions

- **Is this the best method?** The other ways to a name were weighed. Windows' own profiler sees every thread and needs an administrator's rights and a trace of the whole machine. PIX needs the game started from it and changes the timing. Timing single functions by hooks needs to know which ones. Sampling the one thread needs none of that and costs little.
- **The weakest point** is the time a look holds the thread. It is measured against a thread of a program of its own first and has to stay under 2 percent of a frame.

## Proof

- Tests of the rule that picks a long frame, over made up frame times, and of the walk over a stack, against a thread with known calls.
- `brain gates` green.
- One launch by the owner, the usual road by the Ringwerk there and back. The long frames at 3471, 4864 and at 2773, 6155 are in the file, and one function or call path holds most of their extra time.

## Changes

- 2026-12-25, 14:15 to 14:18, the owner wants both causes looked at, "fixing both clip 3 and 4 right?" and "we might need to see and fix that issue at the root cause if possible?" That is taken for the ack, and the physics' thread is looked at beside the game's.
- The recorder names the calls itself, since it can work them out once the thread runs again. So there is no command of `acevo-tools` for it and no file of raw stacks, and a script adds the looks up.
- A look every millisecond cost a busy thread 3.8 to 4.8 of 100 in a program of its own, and one every other millisecond no less. So the game's thread is looked at only once a frame has gone on for 10 ms, two or three times in a usual frame, which by the same measure is about 1 of 100. What it costs in the game the drive shows.
- A dry run against a made up game with a frame 40 ms too long and a step 15 ms too long found both and named the right functions.
- **The owner's drive, 2026-12-25, 14:44 to 14:55**, `logs/carried-1-20261225`. 466 long frames and 26 long steps are written down, menus and loading among them. 94,105 looks held a thread for 31 microseconds on average, 0.4 of 100 of the time, and for 1.04 ms at most.
- No one function holds most of the frames' extra time, as Proof expected. Three things share it, and they are named in BUG-034, the giving back of card memory, a lock in the driver as texture tiles are mapped, and waits for the game's other threads. 38 of 97 frames show none of them for long. 12 of 15 long steps have one cause, the deleting of solid shapes, in `docs/systems/physics-and-the-frame.md`. Who holds the driver's lock is BUG-034's second step.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | done |
| 2 | The recorder and its rule, tests first | | agent | done |
| 3 | The tool that names the functions | | agent | done |
| 4 | The docs and the gates green | | agent | done |
| 5 | The owner's drive | | agent | done |

