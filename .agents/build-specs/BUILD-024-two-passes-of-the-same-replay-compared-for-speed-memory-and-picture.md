---
name: BUILD-024-two-passes-of-the-same-replay-compared-for-speed-memory-and-picture
kind: build-spec
description: the test build notes where each frame of a replay stands and keeps pictures of it, and a tool lines two passes up and says what got slower and which pictures changed
updated: 2026-12-24
links: [todos/TODO-013-a-bench-that-plays-the-same-run-with-and-without-the-mod.md, build-specs/BUILD-022-a-testbench-that-plays-the-same-drive-back-in-the-game-free-roam-too.md, docs/systems/replays.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/compare-two-passes-of-a-replay
born: 2026-12-24
done: 2026-12-24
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
- **Where the picture is taken from**, settled on 2026-12-24 from the 0.10.2 exe. The testbench copies the picture itself, in the game's own end of a frame, `0x1F1CB80`, at the call before the one that hands the picture to Windows. Every list of the frame is on its way to the card by then and the picture is whole and in one known state, so a short list of the testbench's own on the same queue copies it to memory the processor reads. Nothing is copied in a frame that takes no picture.
  - The game has no screenshot of its own. Its one copy of a finished picture belongs to the maker of the car thumbnails, which changes the light for it.
  - Windows can capture the window from outside, but that adds overlays and its own timing, needs far more code and is not there under Proton.
- **Both passes stand at the same moment for each picture.** The game works out once a frame how long the last one took, and the replay, the camera and the world all read that one number, `0x79D933`. So for the last half second before each picture the testbench sets it, to steps of a sixtieth that end on the picture's moment. Every other frame keeps its own length. A jump to the moment would load the world anew. Without the steps the car alone would stand up to a metre further in one pass than in the other.
  - The first pass set the replay's speed instead, which left the camera with the frame's real time. The camera behind the car swings by it, and stood up to 48 cm and 3 degrees off, more than 5 cm in 38 of 153 pictures. In between the two runs agreed to 1 mm on average, and the difference faded within half a second, so it came from the speed alone.
- **The camera** is the object at `+0x910` of the scene the platform object belongs to, its field of view at `+0x28` and its matrix at `+0x2C`. The hook the save key uses reaches it, so nothing new is hooked for it.

## Proof

- Tests of the lining up by replay time, the refusal where cameras differ, the allowance from two passes of one version, and a slow place and a changed picture planted on purpose that are found.
- `brain gates` green, and a player build that holds nothing of it.
- Two passes of one version and one of an older version over the same drive, where the known gain of the newer one shows.

## Changes

- 2026-12-24, 12:51, proven. Two passes with every fix left out and two with every fix on, sessions `pass-2-no-fixes-20261224` and `pass-3-every-fix-20261224`. The cameras stood alike in all 153 pictures, 54 against 71 frames a second, every place faster, and the missing textures the owner had photographed by hand found by the tool. A pass at another clock, heat or size of the pool is told as such. `docs/research/one-drive-with-and-without-the-mod-2026-12-24.md` holds the figures.
- 2026-12-24, one key press plays the replay twice, once for the speed and once more for the pictures, with a sound after each. The owner starts it once and can walk away, and the pictures still cost the speed nothing. The same keys stop it.
- 2026-12-24, the first pass in the game, session `pass-1-every-fix-20261224` with every fix on, worked from its start to its end. 153 of 153 pictures, each whole, without the game's menus and exactly on its moment, and 22,211 frames of the speed run at 72.4 a second, 77 of 100 slower than one at 80. Its pictures are not held against later ones, since the camera swings another way since.
- 2026-12-24, the traffic is set to off in a copy of the drive's file, since the replay carries that setting itself. The owner saw none in the first pass, so the game follows it.
- 2026-12-24, the old version of the first comparison is the same build with every fix left out through `acevo_leave_out.txt`, since a build from before has no testbench that plays a pass.
- 2026-12-24, that old version is not the game without the mod. The guard against the hang, `acevo-tile-wait`, stays in, and on a full texture pool it lets a texture's first load go after 20 s, so some paving stayed black or pale blue, BUG-004. The comparison says so.
- 2026-12-24, the replay stands still at its start while the world loads, in place of playing on and being set back.
- 2026-12-24, the pictures are 2 s apart with no switch for another distance, since nothing asks for one yet.
- 2026-12-24, each pass has a folder of its own in the launch's session folder, so the two passes of one version can come from one launch. The tool takes the second pass of the old version as `--again`.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Where the finished picture is taken from, read from the game | | agent | done |
| 2 | The tests of the comparison | | agent | done |
| 3 | The pass, with the replay's time and camera for each frame | | agent | done |
| 4 | The pictures | | agent | done |
| 5 | The comparison in `acevo-tools` | | agent | done |
| 6 | The docs and TODO-013 | | agent | done |
| 7 | The gates green | | agent | done |
| 8 | The owner's three passes | | owner | done |
