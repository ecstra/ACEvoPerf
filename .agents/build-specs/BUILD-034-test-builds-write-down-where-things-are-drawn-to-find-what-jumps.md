---
name: BUILD-034-test-builds-write-down-where-things-are-drawn-to-find-what-jumps
kind: build-spec
description: a recorder in development builds alone that follows the place of every car, person and house as the game hands it to the card, to tell whether the game writes a wrong place or the card reads one too late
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

Cars, houses and roads flash in other places for a moment, and nobody knows whether the game writes a wrong place or the card gets the right one too late. After this one launch with a graphics change in it tells the two apart.

## Behaviour

All of it is in development builds alone and changes nothing the game does.

- `acevo_frames.csv` has a line for each frame. It says how many things the frame's lists hold, how many of them are odd, how much of the frame's upload buffer was taken as the frame ended, and how much was taken after that and before the next frame starts.
- `acevo_places.csv` has a line for each odd thing, with its mesh, its detail step, its size, its place, its place of the last frame, how far it moved then and how far in the frame before. A thing is odd in two ways.
  - Strange: the place the game gives for the last frame is none that any thing had in the last frame.
  - Jerked: it moved up or down by 0.1 m more or less than in the frame before, or by 1 m to the side.
- `acevo_instances.csv` has a line for each write of instances, for houses, roads and plants, with the frame, the place on the card, how many there are and where the first one stands.
- The summary counts the frames, the odd things and the frames with something taken after their end.

## Edge cases

- The same thing in several lists of one frame, as for the mirror and the shadows. It counts once.
- More than 64 odd things in a frame, as after a jump. The first 64 get a line and the frame's line has the count.
- A thing seen for the first time. Its place is new, so its last place is held against the last frame and it is not jerked.
- A list or a buffer that does not read as the mod knows it. The frame goes without, and the summary says how often.
- A disk that is behind. Lines are dropped and counted, and no thread of the game waits.
- A game build whose bytes differ. Nothing is recorded, with one line.

## Out of scope

- A fix. It gets a spec of its own once the cause is known.
- Turning. A thing that flips without moving is not seen.

## Decisions

- **Is this the best method?** Pictures every 2 s miss what lasts a frame. Reading what the card has in its buffer was weighed, and it is slow memory to read. The lists hold the same places in ordinary memory, one step before they are handed over. So if they are right while the owner sees a thing jump, the fault lies after them, and the count of what was taken after a frame's end says whether that is the reason.
- Following each thing by a number of its own was weighed. The lists have none, and cars of one model share a mesh. The place of the last frame leads from one frame to the next instead.
- **The weakest point** is what the recorder costs in frame rate, since a slower game shows more of the fault. It is measured by the frame rate of the same road in the launch before.

## Proof

- Tests of what counts as odd, over made up frames with a thing that drives, one that leaves for a frame and comes back, one whose last place is wrong and one in two lists.
- Tests of the reading of a list and of the buffer's mark, against memory laid out as the game's.
- `brain gates` green.
- One launch by the owner, the same road before a graphics change and after it.

## Changes

- 2026-12-25, 09:50 to 09:57, the launch, `logs/jumps-1-20261225/`. It answered the question, with two causes in BUG-028. Every list read, and 25,256 frames were followed with none missed.
- **What counts as odd is wrong as built.** The lists hold places from the camera, which was taken for the world. So nearly every moving thing is `strange` and `jerked` finds next to nothing. It served all the same, since every moving thing got its line that way, and `logs/tools/jumps3.py` works out the camera's step of each frame from them. The rule has to take the camera's step off before the recorder is used again.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec | | agent | done |
| 2 | The places in the game with their bytes, and the hooks, tests first | | agent | done |
| 3 | What counts as odd and the files, tests first | | agent | done |
| 4 | The docs and the gates green | | agent | done |
| 5 | The owner's launch | | agent | done |

