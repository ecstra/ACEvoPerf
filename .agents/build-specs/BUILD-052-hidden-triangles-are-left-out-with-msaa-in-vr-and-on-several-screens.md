---
name: BUILD-052-hidden-triangles-are-left-out-with-msaa-in-vr-and-on-several-screens
kind: build-spec
description: the fix with the largest gain in fps rests with MSAA, in VR, on triple screens and in passes with few draws, so it is taught each view of a picture, several samples a pixel and both eyes in one pass
updated: 2026-12-26
links: [todos/TODO-029-the-check-of-single-triangles-with-msaa-a-headset-and-large-models.md, build-specs/BUILD-044-the-depth-step-draws-only-what-may-show-in-two-looks.md, plans/free-roam-at-80-fps.md]
author: ecstra
editor: ecstra
status: acked
branch: fix/hidden-triangles-with-msaa-and-in-vr
born: 2026-12-26
---

## Goal

The check that leaves hidden triangles out won 7 fps in the forest, 58.5 to 65.5. It gives every draw back to the game with MSAA, in VR and on triple screens, so those players win nothing. By the owner's word of 2026-12-26 every fix works everywhere, so the check does its work under each of these, with the same picture.

## Behaviour

**Several samples a pixel.** With MSAA of 2, 4 or 8 samples the check reads the farthest sample of each pixel, and a triangle may show where it can cover any sample.

**Leaves stand still.** With several samples the game has each leaf cover some of a pixel's samples, picked by the pixel and by the number of the triangle in its draw. A leaf keeps the number it has in its piece of the model, whatever else of it is left out, so a picture that stands still does not flicker.

**Several views.** In VR, on triple screens and with four views the game draws each view in passes of its own into its part of one large depth. The check does its work for each view by itself, with its own lists, up to four of them.

**Both eyes in one pass.** With the game's single pass stereo a triangle is kept where either eye may see it, and it is drawn for both.

**Passes with few draws.** The game records a depth pass with fewer than 512 draws into the same list as the work that counts its things, so the check had no place in it. The mod has the game cut such a pass of two draws or more into two pieces with lists of their own, as it cuts a longer one, and the check takes part as always.

**In every mode.** One screen without MSAA is drawn as before, by the same lists. The log says once for each way how it draws, with the samples and the views.

## Edge cases

- **Settings.** MSAA off, 2, 4 and 8. The lowest detail with few draws. A change of any of them in a session starts the check anew for the new picture.
- **Upscaling.** The check goes by the size the game draws at, whatever is made of it later. Frame generation makes its pictures from finished ones.
- **Processor and RAM.** The same work a view as before on the threads that draw.
- **Graphics card.** Compute shaders of model 6.5 as the game's own use, and plain reads of a depth texture. A driver that leaves the work out is noticed as before.
- **Video memory.** 50 MB a view and what its picture takes. Views beyond the first get theirs once the game draws them. Where there is no room that view is the game's.
- **System.** Windows and Proton, no call beyond Direct3D 12's first version.
- **Display.** Any size of a view up to 16,384, at any place in the picture.
- **VR.** One pass an eye, both eyes in one, and four views. The game itself hides nothing by depth with more than one view, `0x1FA4CB1`, so there is more to win there than on one screen.
- **Mode, world, time.** The passes are the same everywhere.
- **Other mods and an update of the game.** The bytes are checked as before.
- A depth of a format the check cannot read, or a view that is not inside of it. That view is the game's, with one line.

## Out of scope

- Hiding whole things by depth with more than one view, which the check covers triangle by triangle.
- Models with 32 bit indices, 39 of 3,161 draws in the forest and most of them drawn one by one, TODO-030.

## Decisions

**Is this the best method?** Yes, by what was read on 2026-12-26.

- **The cause.** The check was built for one picture that fills its depth texture, with one sample a pixel. Nothing in how it works needs that but the way it copies the depth.
- **A check for each view, and not one for all.** The game draws both depth passes of a view before the next view's, and its pass for flags in between needs that depth whole. One check for all would come too late for the first view.
- **A shader reads the depth where a copy cannot.** Direct3D copies a depth as a whole and never one with samples. One screen without MSAA keeps the copy, so nothing changes where the fix works today.
- **The farthest sample.** A triangle that is hidden at the farthest sample of all its pixels is hidden at each of them.
- **A small pass is cut in two.** The guess has to go behind the count of the things and before the first draw, and the game does both in one list. Leaving the guess out there was weighed. The second look alone would draw every plant behind another. The game's own way for longer passes needs two more lists and no second way through the check. All other passes keep the game's rule.
- **A draw with no shader for both eyes stays the game's.** Its count of things is not taken times two, which shows in the key of its pipeline and nowhere else.
- **The weakest point** is VR, since nobody here has a headset. The game has switches that draw as for one on a normal screen, `stereo`, `triple` and `quad`, read at `0x1F152C7`, so all ways can be tried here but the headset itself. Its command line does not pass them on, so the test build sets them.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The rule for samples, views and rectangles, with tests | | agent | done |
| 2 | The shaders for a depth with samples or in parts and for both eyes, proven on Windows' software card | | agent | done |
| 3 | A check for each view, with tests | | agent | done |
| 4 | Depth passes with few draws, with tests | | agent | done |
| 5 | The log and the keys of a test build | | agent | done |
| 6 | The owner's launches with MSAA and with the options for VR and triple screens | | agent | pending |

## Proof

- On Windows' software card, scenes with 4 samples, with a view in a part of the picture and with both eyes in one pass lose no triangle that shows, with Direct3D's own checks on.
- Pictures with and without the check are the same with MSAA and in the emulated VR.
- The turns show the fps with and without it under each.
- A headset itself is for a player to try, TODO-018.

## Changes

- 2026-12-26, 20:05. The draft had the check take part in the list a small pass shares with the count of its things. Read again, the guess would run before that count, so a small pass is cut in two instead.
- 2026-12-26, 20:47 to 20:52. **The owner's drive with MSAA works**, `logs/msaa-1-20261226`, test build b989a30, no crash. At 4 samples the game turned DLSS off by itself and drew 1920 by 1080 pixels.
  - With MSAA 4x 56.1 fps without the fix and 63.3 with it, 1 percent low 43 and 49. A turn is 1.57 ms shorter than the ones beside it, nine in ten chances between 1.02 and 2.13, in 14 of 16 turns less of the card.
  - With DLSS and no MSAA on the same drive 69.8 and 72.8, 0.49 ms, between 0.08 and 0.93.
  - Not held against each other yet are pictures of the game with and without the fix at 4 samples.
- 2026-12-26, 21:07 to 21:23. **The view of a headset on his screen works**, `logs/vr-1-20261226`, test build 834c03b, no crash, one check for each eye. Two launches before it showed one picture, since the test build set the game's switch too late and then in a function nothing calls.
  - In the drive 31.0 fps without the fix and 34.8 with it, 1 percent low 24 and 26, 3.96 ms a frame, nine in ten chances between 3.57 and 4.37, in 20 of 20 turns less.
  - In the replay 32.7 and 37.2, 1 percent low 26 and 29, 3.68 ms, between 3.10 and 4.21, in 37 of 39 turns.
  - 82 moments of the replay kept twice with and twice without the fix, 0 squares that differ more than by themselves.
  - The card holds every frame, at full clock, with 4.2 of 5.1 GB in use. The frame's 48 lists were used up to number 34, so the mod has the game make 96 from here on, for three and four views.
- 2026-12-26, 21:29 to 21:43. **Three screens on his one screen work**, `logs/triple-1-20261226`, test build b6fde8f, no crash, one check for each of the three views of 481 by 812 pixels. The replay alone, with nothing driven.
  - 33.7 fps without the fix and 36.7 with it, 1 percent low 28 and 30, 2.41 ms a frame, nine in ten chances between 2.05 and 2.75, in 37 of 39 turns less.
  - 82 moments kept twice with and twice without the fix, 0 squares that differ more than by themselves.
  - The card holds every frame, 27.3 ms of 27.3, at 1,720 MHz and 84 degrees on average, with 4.4 of 5.2 GB in use.
  - 1,485 depth passes had no list of their own, against 6,116 in the run for a headset, whose renderer made 48.
- 2026-12-26, 21:47 to 21:53. **Four views run and cannot be judged on a normal screen**, `logs/quad-1-20261226`. The fix takes part in all four, two wide ones of 411 by 1080 pixels and two of 549 by 1080 that show the middle at 0.35 of the angle, `0x204DE20`. No crash.
  - The two of the middle are black but for a fence. They are as black without the fix, and as black in the menu with every fix of the mod left out, `logs/quad-2-20261226`. So the game does it, or the way the test build asks for these views, and no part of the mod does.
  - In 18 moments of the replay the two wide pictures show no square that differs with the fix. The middle ones prove nothing, and the run was too short for a frame rate.
  - Whether the middle is whole can only a headset with four views show, so TODO-018 names it.
- 2026-12-26, 21:54 to 22:09. **With MSAA leaves flickered**, `logs/msaa-2-20261226`, test build b6fde8f, MSAA 4x, the replay. 65.0 fps without the fix and 67.8 with it, 1 percent low 50 and 52, 0.64 ms a frame, nine in ten chances between 0.36 and 0.91.
  - All 82 moments differ, 36,116 squares in all. Two pictures of one moment without the fix differ in 267 to 5,204 pixels by more than 24 of 255, and two with it in 9,021 to 22,048. All of it is in leaves, grass and thin branches, as often lighter as darker, so nothing is lost.
  - **The cause.** The pixel shaders of the game's depth passes 7 to 10 for leaves cut out by their samples turn the samples a leaf covers by a hash of the pixel and `SV_PrimitiveID`, where `alphaToCoverageRotateSamples` is set. The check hands triangles out in the order its threads finish, so a leaf had another number in each frame. With one sample a pixel the number changes nothing.
  - **The way taken.** In such a draw, known by the key of its pipeline, the guess puts each triangle in the place of its number in its piece of 256, and what is left out is a triangle with one corner three times, which the card drops at once. The second look's own triangles stand in any order, so all that may show goes into the next guess.
  - **The other ways.** An order that is the same each time still moves a leaf's number once another one hides or shows, which the wind does all the time. No turning at all is another picture than the game's. Leaves drawn whole give most of the gain back. The number the game itself gives cannot be had, since a command starts at nought, so a leaf past the first 256 triangles covers other samples than without the fix, as many of them and always the same.
  - In the lab's forest it costs 0.04 ms of 13.5 and a third more room for corners, so the room is 5.2 million words now, 6 MB more a view. That also ends the shortage the run for a headset showed. Ten faults planted in the new code were all caught.
