---
name: BUG-017-things-show-in-the-wrong-place-and-shape-after-a-jump-then-pop-right
kind: bug
description: in a free roam replay the ground, the road and the buildings first show in the wrong place or shape, though sharp, and then pop to where they belong
updated: 2026-12-25
links: [bugs/BUG-015-the-graphics-card-faults-while-the-game-drops-a-lot-at-once-and-the-game-ends.md, bugs/BUG-004-the-terrain-shows-through-the-road-in-free-roam.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-23
---

## Problem

In a free roam replay of the Eifel map the ground shows in the wrong place and then shifts to the right one. After it come the road and the buildings, sharp but in the wrong shape and place, and they pop to where they belong a moment later. Seen by the owner on 2026-12-23 while the replay was jumped about in, on 0.10.2 with the test build.

## Evidence

- The owner on 2026-12-23 at 20:59, in chat: "The replay is also revealing a lot. Like I can see the issue of ground appearing in the wrong place, then shifting to right place, then comes the road and buildings (appearing in wrong shape and place, but high-res) and then popping into its correct place, etc..."
- A blurry thing that turns sharp is a texture that comes late. A sharp thing in the wrong shape and place is something else, and it fits an object drawn for a moment with another object's data, its place or its mesh. That is a guess and nothing measured backs it yet.
- BUG-015, the graphics card fault, comes within about a second of such a jump, and a shader that reads with another object's data could cause both. That link is a guess too.
- BUG-004 holds the road that comes late with the ground below it always there, which is part of the same order of things.
- 2026-12-23, read in the game's code: the memory that holds where each object stands is handed out again one frame after an object goes, a frame sooner than textures and meshes. As far as read that is safe, since the new values land only after the last frame is drawn, and two copies to one place keep their order. BUG-015 holds the details. So the reading found no cause for this yet.
- Not yet known: whether it shows in a drive too, whether it shows with the fixes left out, and how many frames it lasts. A run of pictures from the replay would answer the last.
- 2026-12-25, 13:18, the owner puts it before the houses. "arent we doing the road and world fix first? (misplaced location and wrong shape finetuning itself?)" At 13:13, "whatever it is, we need to make sure its seamless and thats all that matters". So a fix counts once the change cannot be seen.
- **One cause that is certain, for the ground far away.** The game changes a piece of ground from one shape to the next finer one at once, with no blend, at about 160, 320 and 640 m, `docs/systems/the-free-roam-ground.md`. BUG-004 has how far the shapes differ and how much of the road the coarse ones cover.
- **Ruled out near the car, for the drive of 2026-12-25, 12:44 to 13:17.** In 315 readings of three rounds no ground coarser than the finest was drawn within 128 m, `logs/tools/ground1.py`. Roads were short of their detail in 13 of 450,398 readings and never for over a second, `roads1.py`. No car jumped at 50 m, BUILD-036.
- So three measured faults were found and two of them fixed, and the owner still sees things jump. What he sees has never been caught in pictures. A recording of the screen, saved the moment he sees it, holds it frame by frame, and the development build says what stood there.
- 2026-12-25, 13:23 and 13:34, the owner. "I never said distant roads. Its the roads just near me. Dont you recall what happens when we seek a replay too fast? first the wrong shapes at wrong place draws and then it comes to right place as right shape", and "it loads the wierd shape only for a bout a few frames and then its normal road. Oh and same for the entire world (houses, etc...)".
- **Four clips of his screen at 60 frames a second, 13:26 to 13:29, `logs/clips-1-20261225/video/`, two replays with many skips in them, the development build with every fix on.** Read frame by frame, a skip goes like this.
  - The first pictures show flat stand in ground with no road and few trees. The car stands tilted, since it is placed for the ground that is not there yet. Then the right ground comes, and the road last.
  - A skip to 2:58 of the usual replay took 11 pictures, 0.18 s, two of the game's own frames, until ground, road, rail and trees all came at once. A skip to 1:21 had the right ground at once and the road 2.5 s later. A skip to 1:37 had no road and the flat ground for the 3 s until the next skip.
  - In at least 4 of 12 skips laid side by side the road is missing at first. Buildings and signs come late too.
  - The start of a replay has the flat ground, then for about 4 s no ground at all, black with cars and people in the air, then all of it. In those seconds the fourth level's heights were there for every piece asked for and 8 of 100 pieces were drawn. The game also asks for the square's picture, `0xC9FC73`. Why the coarser ground is not kept meanwhile is not read.
- **A normal start of free roam does not show it.** In three launches the ground was at its finest 1 to 2 s after the world came up, and in the one that was timed 3 s before the page of the drive opened, `logs/turns-1-20261225/`. The game holds its loading screen until then. Free roam replays exist in the development build alone.
- **While driving, no road close ahead was missing.** Every piece 40 to 160 m ahead that is in the list of drawn roads at all was in it each time, but for one second with two pieces, in three stretches of two drives, `logs/tools/roads2.py`. That list is read once a second, so a fault of a few frames would slip through.
- **A lead for the few frames, not proven.** `acevo_instances.csv` has every write of where houses, roads and plants stand. In a drive about 25 to 40 times a second a place on the card is written for another thing within 100 frames of the last write, at the least after 1 or 2 frames, `logs/tools/flips2.py`. BUG-015 has it that this memory is handed out again a frame early. If a thing is still drawn from its old place in that moment, it shows in another's place and shape. In the clips nothing was seen that must be this. A recorder of who draws from which place, held against who was given it, would tell.
- **In a plain drive the world shifts for another reason.** The owner saved four clips of plain driving on 2026-12-25 at 13:59, `logs/drive-clips-20261225/`. In none of them a thing stands in another's place or shape. The world leaps as a whole, where the physics stalls, which BUILD-038 carries over, and where a frame of the game's takes far too long, BUG-034. A car that dropped for one picture had the ground of an earlier visit, BUILD-036. So what is left of this bug is the skip in a replay.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Read which memory holds an object's place and mesh, and how long the game keeps it after the object goes | BUG-015 | agent | done |
| 2 | Pictures of every frame after one jump, with the fixes and without, once the testbench can take them | BUILD-022 | agent | done |
| 3 | A cause, then a fix spec or a note that it is the game's to fix | | agent | pending |
| 4 | Pictures of the frames after one jump, with the fixes and without, once the comparison keeps pictures (BUILD-024) | | agent | pending |
| 5 | A screen recording of the moment the owner sees something jump, read frame by frame with the development build's logs beside it | | agent | done |
| 6 | Whether a thing is ever drawn from a place on the card that was given to another, by a recorder in the development build, and a clip of a plain drive | | agent | skipped |
