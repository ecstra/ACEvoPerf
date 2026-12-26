---
name: BUILD-045-the-first-look-goes-by-what-showed-and-tests-nothing
kind: build-spec
description: the check of single triangles remembers on the card which triangles showed in the frame before, so its first look no longer reads a corner and the check costs a third less
updated: 2026-12-26
links: [plans/free-roam-at-80-fps.md, build-specs/BUILD-044-the-depth-step-draws-only-what-may-show-in-two-looks.md, docs/research/where-the-corners-go.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/a-cheaper-check
born: 2026-12-26
done: 2026-12-26
---

## Goal

The two looks of BUILD-044 win far more than they cost, and still cost 0.74 to 1.26 ms of a frame in the game. Both work out every triangle of every tree in view. After this the first one works out none. It draws what the second look of the frame before found showing. The picture stays the same, and the check gets about a third cheaper.

## Behaviour

- The second look looks at every triangle and not only at those the first one left out. For each piece of 256 triangles it keeps on the card which of them surely show, under a name made of the thing, the model and the piece.
- The first look of the next frame looks each piece up by that name and has the depth pass draw those triangles. A piece it does not find is left to the second look. It reads no corner, no matrix and no depth.
- A leaf that shows only because of the room it gets for the wind is drawn as before and not kept, so it comes after what surely shows and mostly falls behind it.
- Whatever stands in the memory, the picture is right. A triangle too many is drawn where it stands, and one too few is found by the second look in the same frame.
- The summary goes on telling how many triangles the first look drew and how many the second one added.

## Edge cases

- The first frame, a jump, a cut of the camera, a fast turn. Nothing or little is known, and the second look draws what shows, as it did.
- A thing whose number on the card goes to another one. The names no longer match, or the wrong triangles of the right model are drawn for a frame. Both cost time alone.
- Two pieces that want the same place. Each has two to choose from. It takes its own, else one nobody used in the last frame, else none, and then the second look draws it each frame.
- A piece that no longer shows gives its place up. One whose thing left the view keeps it until another piece needs it, since its age tells that nobody uses it.
- Two pieces writing to one place at once, so that one's name stands over the other's triangles. That is the case of wrong triangles above.
- A thing that turns to the camera by itself. It is drawn whole and kept whole.
- A frame the check rests for. The memory waits and is as good as it is old.
- 6 GB of video memory. The memory takes 2.4 MB, on every card and at every resolution.
- AMD, Intel and Proton. The shaders use nothing the ones before did not. Only a player's machine can show their gain there, TODO-018.

## Out of scope

- A small copy of each model's corners, which made the second look another 0.25 ms cheaper in the lab. It would hide triangles that show if the game put another model in the same place, so it needs a proof of its own first.
- Boxes around the pieces. On paper they spare 19 of 100 triangles in the village and 41 in the forest, for the same risk.

## Decisions

- **Is this the best method?** The cost was taken apart in the lab on the 50 fps forest at 1,387 MHz, where both looks take 1.79 ms. Left without the depth it stays the same, without the maths too, and with fewer reads at once as well. Without reading the corners it falls to 0.78 ms. So each look pays for reading corners, and the first look can do without them. It falls from 0.89 to 0.25 ms, and the second one rises from 0.90 to 1.01, since it looks at all of them now.
- Keeping what the second look calls visible with its room for the wind was tried first. It costs the depth pass 0.12 ms, since leaves that may show are then drawn among those that do and no longer behind them.
- One place for each piece was tried. 35,000 triangles of 800,000 came late in every frame, and some trees had to be drawn whole for want of room in the second look. With two it is 256 triangles.
- Looking at what was drawn only every fourth frame won another 0.07 ms and keeps triangles that are long hidden. It is not worth it.
- **The weakest point** is whether a thing keeps its number on the card from one frame to the next, which a captured frame cannot show. If it does not, the second look draws most of the frame and the check gets dearer. The summary tells, since the first look has to draw at least as large a share as in the drive of 2026-12-26.

## Proof

- The tests on the software card, among them one that a memory of nothing, of everything and of random triangles ends in the same picture.
- The lab on four captured frames with the shipped shaders, the depth the same to the bit and the time of each list before and after.
- The owner's replay or drive with the summary's numbers.
- `brain gates` green.

## Changes

- 2026-12-26, 12:05. **Things keep their number.** In the owner's long replay, `logs/memory-1-20261226`, the first look drew 20 of 100 triangles and the second one added 16, the same shares as before, so the weakest point holds. The replay ran at 68.2 fps without the check and 73.0 with it, 1 percent low 46 and 49, the card 1.04 ms less in 71 of 85 turns. The check itself went from 0.74 to 0.62 ms in the quick quarter of the frames and from 1.26 to 0.94 in the slow one. The guess alone takes 0.18 ms.
- 2026-12-26, 12:20. **The room was still short** in that replay. The fullest frame wanted 572,346 commands of 524,288 and 3.24 million words of 3.15, 5,040 draws in 14,703 frames were drawn whole and 5.6 draws of the main pass a frame found none before them. So the room grows by 10 MB, to 786,432 commands and 3.67 million words. All lists together stay below 53 MB at the owner's picture. The next launch has to show both numbers go down.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec | | agent | done |
| 2 | The shaders and their tests | | agent | done |
| 3 | The memory and the number of the frame in the mod | | agent | done |
| 4 | The lab on four frames, time and pictures | | agent | done |
| 5 | The owner's replay, with the share of the first look | | agent | done |
| 6 | The docs, and the gates green | | agent | done |

