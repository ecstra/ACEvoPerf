---
name: BUILD-024-two-passes-of-the-same-replay-compared-for-speed-memory-and-picture
kind: build-spec
description: the test build notes where each frame of a replay stands and keeps pictures of it, and a tool lines two passes up and says what got slower and which pictures changed
updated: 2026-12-24
links: [todos/TODO-013-a-bench-that-plays-the-same-run-with-and-without-the-mod.md, build-specs/BUILD-022-a-testbench-that-plays-the-same-drive-back-in-the-game-free-roam-too.md, docs/systems/replays.md]
author: ecstra
editor: ecstra
status: draft
branch: feat/compare-two-passes-of-a-replay
born: 2026-12-24
---

## Goal

The owner drives once. After that every version of the mod is played the same drive by the game, and a tool says where it got faster or slower, where memory ran short and which pictures changed. The saving of a drive and the jump test are in since BUILD-022, and this is the rest of it.

## Behaviour

- It lives in `acevo-testbench`, in the test build alone, and in `acevo-tools`.
- **A pass.** The owner starts the replay from the game's menu and leaves it alone. One key press starts the pass. The testbench waits until no load is open, sets the replay to its start and lets it run to the end without a jump. A sound marks the end.
- **What is noted.** For each frame the replay's time, where the camera is and where it looks, beside the files the test build writes already.
- **Pictures.** In a pass of its own the testbench keeps the finished picture at set times of the replay, every 2 s unless told otherwise, since keeping pictures costs time and would spoil the speed.
- **Comparing.** `acevo-tools replay <old> <new>` lines two passes up by the replay's time. It gives the frame rate and the 1 percent low for the whole drive, the ten places that got slower or faster the most, the texture memory at the same moments and the pictures that differ, worst first and side by side.
- **What differs by itself.** The same version is played twice first. Only what differs by more than those two do counts as a change.

## Edge cases

- The camera or the start of the two passes differs. The tool sees it from the noted camera and refuses to compare those stretches.
- The two passes ran at other clocks, another heat or with a texture pool of another size, as the game chose on 2026-12-24. The tool says so beside the result.
- The owner stops the replay or changes the camera on the way. The pass ends there and says how far it came.
- A load is still open after 60 s at the start. The pass starts all the same and notes it.
- A replay from before a game update no longer loads. A new drive is recorded.
- The replay carries the driver's name and Steam number. It stays in `logs/`, which git ignores, and no picture or file of it leaves the machine.
- A game build whose places or bytes differ. The testbench stands down with one line.

## Out of scope

- The checks that run during any drive, such as counting what was hidden and should have been seen. Each comes with the step it belongs to.
- The bench for single captured frames. It stays the one check to the pixel.
- Starting the game or a replay without the owner.

## Decisions

- **Is this the best method?** BUILD-022 weighed the other ways, a camera path of the mod's own, a capture of every frame, GFXReconstruct and a switch within one drive, and what it learned since speaks for the game's own replay. A free roam replay loads, plays and looks right, and it runs the same loads and the same drawing as play does.
- Traffic is made up anew on each play, so passes that are compared are played with traffic off where the replay follows that setting. Where it does not, the allowance from two passes of one version covers it.
- A replay ran at 77.5 fps where its drive ran at 66.4, so passes are held against passes and never against a drive.
- The drive is the owner's of 2026-12-24, five minutes over many roads, in session `entries-3-drive-20261224`.
- **The weakest point** is that clouds and wind move by themselves. The two passes of one version measure how much that is. If it hides what matters, pausing the replay for each picture is the next thing to try, which the game can do.
- Still open is where the finished picture is taken from, the picture the game hands to Windows or its own screenshot. It is the first step, and it is settled by which one costs the game no change.

## Proof

- Tests of the lining up by replay time, the refusal where cameras differ, the allowance from two passes of one version, and a slow place and a changed picture planted on purpose that are found.
- `brain gates` green, and a player build that holds nothing of it.
- Two passes of one version and one of an older version over the same drive, where the known gain of the newer one shows.

## Changes

None yet.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Where the finished picture is taken from, read from the game | | agent | pending |
| 2 | The tests of the comparison | | agent | pending |
| 3 | The pass, with the replay's time and camera for each frame | | agent | pending |
| 4 | The pictures | | agent | pending |
| 5 | The comparison in `acevo-tools` | | agent | pending |
| 6 | The docs and TODO-013 | | agent | pending |
| 7 | The gates green | | agent | pending |
| 8 | The owner's three passes | | owner | pending |
