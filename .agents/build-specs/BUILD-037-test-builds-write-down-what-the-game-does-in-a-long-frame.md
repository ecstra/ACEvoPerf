---
name: BUILD-037-test-builds-write-down-what-the-game-does-in-a-long-frame
kind: build-spec
description: a recorder in development builds alone that keeps what the game's own thread was busy with whenever a frame takes far longer than its neighbours, to name what makes the world snap at the same places
updated: 2026-12-25
links: [bugs/BUG-028-cars-and-houses-flash-in-other-places-more-often-after-a-graphics-change-and-at-low-frame-rates.md, docs/ops/measuring.md]
author: ecstra
editor: ecstra
status: draft
branch: fix/things-that-jump-out-of-place
born: 2026-12-25
---

## Goal

While driving, the world snaps at the same places on the road in every drive. The game's own thread takes 30 to 55 ms for a frame there where 15 is usual, and nobody knows with what. After one launch with this the code that takes the time has a name, so the next spec can take the stall away.

## Behaviour

All of it is in development builds alone and changes nothing the game does.

- A thread of the mod's looks at the game's thread once a millisecond while a frame runs, and keeps where it is and the calls that led there.
- Frames of the usual length are thrown away. One that takes over 8 ms longer than the middle of the last 31 is written to `acevo_long_frames.bin`, with its start, its length and its samples.
- `acevo-tools stalls <session>` names the functions by their places in the exe, adds up the time by function and by call path, and lists the long frames with the time of day. Each is held against a usual frame, since a few of those are kept too, one in every 500.
- The summary counts the frames, the long ones and the samples, and says how long the game's thread was held for a sample at most.

## Edge cases

- The game's thread waits for another one, for the card or for a lock. The samples show the wait and the calls that led to it, and the tool says so. Which thread it waits for is a second step.
- The thread is held while it owns a lock of Windows' own. So while it stands still the mod only copies its registers and the top 32 KB of its stack into memory taken beforehand, and calls nothing else. The calls are worked out later by the tool.
- A stack deeper than that. The path ends early and is marked.
- Code outside the exe, as in the driver or in DirectStorage. It gets the file's name and the place in it.
- A loading screen or a menu with frames of a second. At most 200 samples a frame are kept.
- A disk that is behind. Frames are dropped and counted, and no thread of the game waits.
- A game build whose bytes differ. The top of the frame is not found, nothing is recorded, with one line.

## Out of scope

- The fix. It gets a spec of its own once the code has a name.
- The leaps after a stall, which a gentler clock could spread. Tried on recorded drives, it trades one for the other.

## Decisions

- **Is this the best method?** The other ways to a name were weighed. Windows' own profiler sees every thread and needs an administrator's rights and a trace of the whole machine. PIX needs the game started from it and changes the timing. Timing single functions by hooks needs to know which ones. Sampling the one thread needs none of that and costs little.
- **The weakest point** is the time a sample holds the thread. It is measured on the bench's player first and has to stay under 2 percent of a frame, and a drive with it is compared with one without.

## Proof

- Tests of the rule that picks a long frame, over made up frame times, and of the tool's walk over a stack, against stacks of a program of its own with known calls.
- `brain gates` green.
- One launch by the owner, the usual road by the Ringwerk there and back. The long frames at 3471, 4864 and at 2773, 6155 are in the file, and one function or call path holds most of their extra time.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | pending |
| 2 | The recorder and its rule, tests first | | agent | pending |
| 3 | The tool that names the functions | | agent | pending |
| 4 | The docs and the gates green | | agent | pending |
| 5 | The owner's drive | | agent | pending |

