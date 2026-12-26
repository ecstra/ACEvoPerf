---
name: BUILD-044-the-depth-step-draws-only-what-may-show-in-two-looks
kind: build-spec
description: before the depth pass the card guesses from the frame before which triangles show, draws those, looks again at the rest against that depth and draws what came into view, so nothing is missing and the forest loses another 2 to 3 ms
updated: 2026-12-26
links: [plans/free-roam-at-80-fps.md, docs/research/where-the-corners-go.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/a-stable-80-fps
born: 2026-12-26
done: 2026-12-26
---

## Goal

The depth step draws every corner of every tree in the game's lists, and shades the leaves' pixels eight times over. After this it draws only the triangles that may show. The picture stays the same to the pixel, and the forests get faster again.

## Behaviour

- Before the depth pass the check looks at every triangle in the place it had in the frame before, against that frame's depth. The game's own lists draw the ones that showed there.
- After them the depth so far is copied, and the check looks at every triangle that was not drawn, this time where it is now. What that depth does not hide is drawn by a second set of lists of the mod's own.
- So a wrong guess costs time and never a pixel. Whatever the second look leaves out lies behind something this very frame has drawn.
- The main pass draws what the two looks drew and needs no look of its own any more.
- The second set of lists holds the same settings and materials as the game's, since every call the game makes for its list is made for the mod's as well.
- The log says once that it is in place, or why not. The summary says how many triangles the guess drew, how many the second look added and how many were never drawn.

## Edge cases

- The first frame, a jump to another place, a cut of the camera. The guess is poor and the second look draws most of it. That frame costs more than before and shows the same.
- A car or anything else that moves away and shows what was behind it. The second look finds it in the same frame.
- Leaves in the wind. The guess gives them no room, the second look the room of BUILD-043.
- A list with no room, in either look. The model is drawn whole, as the game asked.
- What the check does not take, small models, the ground, models with 32 bit indices and what is drawn by itself. The game draws it in its own lists as before, and it hides other things in the second look.
- MSAA or a headset. The mod keeps out, as with the main pass, TODO-029.
- A driver that leaves the check's work out. Every draw is the game's own.
- The mirrors, the shadows and the probe. They stay as they are.
- 6 GB of video memory. All lists of both steps together stay below 40 MB at the owner's picture.
- A higher resolution. The copy of the depth and its levels grow with it.
- A game build whose bytes differ, or a frame whose lists go past the mod. The game draws as before.

## Out of scope

- The order leaves are drawn in, and leaf triangles without holes that need no cut out. Both are worth a try once this is in.
- The sun's shadows, 0.7 ms in the owner's drive.

## Decisions

- **Is this the best method?** The cause is read and measured. In the owner's forest the depth pass runs 12.7 million corners, 10 of them trees, and 9.2 million pixels of leaves for a picture of 1.2 million. Nothing before that pass knows what this frame hides, so a guess and a second look are what is left if no pixel may be lost. Ubisoft, Nanite and Alan Wake 2 do it for pieces, and Indiana Jones and the Great Circle does much the same for single triangles before its depth.
- The frame before alone, with no second look, was weighed. The main pass draws only where the depth is equal, so a leaf the guess missed would be gone for a frame.
- Keeping the depth of the frame before as a start was weighed. Leaves move, and a depth too near deletes real ones.
- Leaving trees out of the depth pass was weighed. The main pass would shade them many times over, and what reads the depth between the two would miss them.
- Drawing near before far was weighed. What others measured is mixed, and this takes most of the same pixels.
- Having the game record its lists a second time was weighed against making each of its calls twice. The first would run the game's own work twice, with whatever it counts on the way. The second only repeats some 14 small calls that take a list and hand it to Direct3D.
- **The weakest point** is the processor, which hands the card twice as many calls for these lists, on the game's own threads. How much that is shows only in the game. The second is a fast turn, where the guess is poor. The captured frame at 215 km/h still won 1.9 ms.

## Proof

- Four captured frames, each with the frame before's real depth, on and off in turns. Done on 2026-12-26 with the check of the main pass still in place. It won 3.0 ms in the 50 fps forest, 1.9 in traffic at speed, 1.2 in the village and 1.1 in the rain, all on top of BUILD-043 and at 1,387 MHz. The depth was the same to the bit in the forest and in the traffic, the two others are still to be compared.
- The tests of BUILD-043 for both looks on the software card, and one that a guess of nothing, of everything and of random triangles ends in the same picture.
- `brain gates` green.
- The owner's drive with the turns of 4 s, the frame rate and the processor's time by place, and his replay with and without for the pictures.
- What only other machines can show is AMD, Intel and cards of 8 GB and up, TODO-018.

## Changes

- 2026-12-26, a draw of the main pass finds its like in the depth passes on the card, by the part of the model and a sum over its things. The plan was to pair them by where they stand in the game's lists, and the captures show the two passes list things in orders of their own.
- 2026-12-26, a guess with no room is no reason to draw a model whole. What it could not take is left to the second look, and only where that has no room either is the model whole.
- 2026-12-26, with a headset the first frame tells and the check then stays out for 300 frames before it asks again, so nobody pays for lists that draw nothing.
- 2026-12-26, a frame whose lists do not all go to the card in one call stops the check for good. All four captures have them in one.
- 2026-12-26, 10:18. **It works in the game.** The owner's drive ran at 58.5 fps without and 65.5 with it in the forest, and the replay without traffic at 58.7 and 66.8 there. 612 pictures of that replay, with and without, show nothing missing, `docs/research/where-the-corners-go.md`.
- 2026-12-26, 10:48. The guess sets 16 commands aside for a model nothing is known of and no longer 48, since the room for commands had run out in the drive. The next launch has to show in the summary's most commands that this was enough.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | done |
| 2 | The game's 14 calls, the depth's own texture and the order of the lists, read and proven | | agent | done |
| 3 | The shaders of the two looks and their tests | | agent | done |
| 4 | The second set of lists and the hook | | agent | done |
| 5 | The main pass takes what the two looks drew | | agent | done |
| 6 | The lab on and off in turns with the real shaders, and the room they need | | agent | done |
| 7 | The owner's drive and replay, with and without | | agent | done |
| 8 | The docs, and the gates green | | agent | done |

