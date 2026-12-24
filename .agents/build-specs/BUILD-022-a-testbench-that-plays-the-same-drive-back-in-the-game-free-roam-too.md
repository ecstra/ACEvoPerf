---
name: BUILD-022-a-testbench-that-plays-the-same-drive-back-in-the-game-free-roam-too
kind: build-spec
description: the test build saves a free roam drive as one of the game's own replays, plays it for the old and the new mod and compares speed, memory and pictures at the same moments
updated: 2026-12-24
links: [todos/TODO-013-a-bench-that-plays-the-same-run-with-and-without-the-mod.md, docs/systems/replays.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/testbench-that-plays-a-drive-back
born: 2026-12-23
done: 2026-12-24
---

## Goal

The owner drives once. After that every version of the mod is played the same drive by the game itself, and a tool says where it got faster or slower, where memory ran short and which pictures changed. Nobody has to notice a fault while driving any more.

## Behaviour

- A new crate, `acevo-testbench`, holds it. It is in the test build alone, behind the same switch as the diagnostics, so no player ever gets it.
- **Saving a drive.** In free roam Ctrl+Shift+F9 has the game save what it recorded, up to its own limit of 1,000 s, as one of its own replays. A line in the mod's log says that it was asked for, and the game's log says whether it was written.
- **Playing it.** The owner starts the replay from the game's replay menu and leaves it alone. The testbench notes for each frame the replay's time, where the camera is and where it looks, beside the files the test build writes already.
- **Pictures.** In a pass of its own the testbench keeps the finished picture at set times of the replay, every 2 s unless told otherwise. It is a pass of its own, since keeping pictures costs time and would spoil the speed.
- **Comparing.** `acevo-tools replay <old> <new>` lines two passes up by the replay's time. It gives the frame rate and the 1 percent low for the whole drive, the ten places that got slower or faster the most, the texture memory at the same moments and the pictures that differ, worst first and side by side.
- **What differs by itself.** The same version is played twice first. Only what differs by more than those two do counts as a change.

## Edge cases

- The game refuses to save, since nothing is recorded or the track's surface is not. The log says so and nothing else happens.
- A drive longer than 1,000 s. The game keeps the end of it, and the log gives the length saved.
- The camera or the start of the two passes differs. The tool sees it from the noted camera and refuses to compare those stretches.
- The two passes ran at other clocks or another heat. The tool says so beside the result, from `gpu.csv`.
- A replay from before a game update no longer loads. A new drive is recorded.
- The replay carries the driver's name and Steam number. It stays in `logs/`, which git ignores, and no picture or file of it leaves the machine.
- A game build whose places or bytes differ. The testbench stands down with one line.

## Out of scope

- The checks that run during any drive, such as counting what was hidden and should have been seen. Each comes with the step it belongs to, into this crate, and runs in a replay as well.
- The bench for single captured frames. It stays the one check to the pixel.
- Starting the game or a replay without the owner.

## Decisions

- **Is this the best method?** The game has a recorder in every mode and asks each whether to start it, and free roam's answer is a plain no, read from the 0.10.2 exe and written up in `docs/systems/replays.md`. The test build has free roam give the answer the other modes give by default. So the drive comes back through the game's own way, with the car in the picture, and the world loads and draws as in play. Nothing has to be steered by the mod.
- A camera path of the mod's own was weighed. It needs the camera taken over every frame, has no car and no traffic in the picture, and is the way to go only if the game's replay fails in free roam.
- Keeping every frame as a capture was weighed. One is 1.1 to 1.5 GB, so eight minutes would be about 19 TB, and none of the mod's work on the processor would run.
- GFXReconstruct, which records all a game sends to the graphics card, was weighed. Its guide says it could not fully support DirectStorage, and it has the same blind spot.
- Switching a fix on and off within one drive was weighed. It is good for what can change from one frame to the next. The memory steps that come next cannot, since textures take seconds to load again.
- Testing on the tracks alone, whose replays work today, was weighed. The faults and the slow places are in free roam.
- **The weakest point** is that no free roam replay was ever seen. It may not load, traffic may be missing, or the world may load late around the car. So the first step builds the saving alone, a few lines, and one launch of the owner's settles it before the rest is built.
- The second weakest is that clouds, wind and perhaps traffic move by themselves. Playing the same version twice measures how much that is. If it hides what matters, pausing the replay at a set time for each picture is the next thing to try, which the game can do.
- The owner asked for a crate of its own on 2026-12-23. The rule that every probe lives in `acevo-diag` gets a line for it.

## Proof

- Tests of the lining up by replay time, the refusal where cameras differ, the allowance from two passes of one version, and a slow place and a changed picture planted on purpose that are found.
- `brain gates` green, and a player build that holds nothing of the crate.
- The owner's first launch, a drive of two minutes, the key, and the replay played from the menu.
- Two passes of one version and one of an older version over the same drive, where the known gain of the newer one shows.

## Changes

- 2026-12-23, the first launch, a development build of 25c6286. The key was heard and no save was asked for, since the recorder held nothing. The plan had free roam recorded already, which was wrong. The recorder is made there and never started, since free roam's mode says no to being recorded. The test build now points that one answer at the default yes, and the game starts and stops the recording by itself.
- 2026-12-23, the second launch, a development build of 5ae4b13, session `replay-2-20261223`. **A free roam replay saves, loads and plays**, 202 s in a file of 0.6 MB, with the car on its route and other cars on the road. It ran at 77.5 fps where the drive itself ran at 66.4, so passes are held against other passes and never against a drive.
- The world is not whole when a replay starts, for about 7 s here, and after a jump for up to 39 s. So a pass never jumps, and it waits at the start until no load is open.
- Jumping about in the replay ended in a graphics card fault, which is BUG-015. The testbench can bring it on at will, so it is settled before the comparison is built.
- **The traffic is not part of the replay.** The game makes it up anew for each play, and it goes on while the replay is paused or runs backwards. So two passes never show the same cars. Passes that are compared are played with traffic set to off where the replay follows that setting, and otherwise the allowance from two passes of one version has to cover it.
- Before the comparison comes a jump test. The testbench jumps to the same places of the replay at the same pace and waits for the loads to be done in between, through the game's own function for it. Jumps by hand cannot settle BUG-015, since they differ each time and outran the game in the third launch, BUG-016.
- A sound tells the driver whether the save went through, since nothing on the screen does and the first launch left the owner guessing.
- 2026-12-23, the save key and the jump test merged into 0.5 on the owner's word, before the comparison, since the fix for BUG-015 needs the jump test. Steps 3 to 8, the comparison, moved to BUILD-024 with a branch of its own on 2026-12-24.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The key that saves a free roam drive, in the new crate | | agent | done |
| 2 | The owner's launch, does a free roam replay save, load and look right | | agent | done |
| 3 | The tests of the comparison | | agent | skipped |
| 4 | The replay's time and camera for each frame, and the pictures | | agent | skipped |
| 5 | The comparison in `acevo-tools` | | agent | skipped |
| 6 | The docs, TODO-013 and the rule | | agent | skipped |
| 7 | The gates green | | agent | skipped |
| 8 | The owner's three passes | | agent | skipped |
| 9 | The jump test for BUG-015, before step 3, the same jumps with and without the fixes | | agent | done |

