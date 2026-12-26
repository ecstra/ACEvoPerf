---
name: how-the-sun-s-shadows-are-drawn
kind: doc
description: how the game places, culls and draws the pictures of the sun's shadows, how the lighting reads them, how what moves differs from what stands still, and what the lab measured of keeping them
updated: 2026-12-26
links: [docs/research/what-is-left-after-the-hidden-triangles.md, todos/TODO-036-keep-the-sun-s-shadows-of-things-that-stand-still.md]
author: ecstra
editor: ecstra
---

Read from the exe of 0.10.2, stamp 6b22c5e3, and from two captured frames, a forest and a road with traffic, on 2026-12-26. Times are the lab's, with the card held at 1,387 MHz. A drive runs at some 1,700.

## The pictures

- The sun's shadows are slices of one texture, D16_UNORM, cleared to 0 and drawn with the greater depth winning. On the owner's quality, Medium, there are three of 1,024 by 1,024, which cover 152, 398 and 1,458 m. A fourth slice belongs to the player's own car.
- The texture is made at `0x1FCFEE1` with its format and its four slices written into the code, as large as the largest picture of the quality.
- The qualities are tables filled at `0x1FD99C0`, each with the distance, the blend, the bias and the size of its pictures. The lowest has 512 texels a side, the second 512 and 1,024, Medium three of 1,024, the next 1,024 and 2,048, and the highest four of 2,048. A fifth table with 4,096 lends its distances alone, where the byte at `+0x1D5B40` of the renderer is set, `0x1FCB300`.
- All of them are drawn anew in every frame. Each is a pass of its own in the list of passes, kind 6, or 7 for the farthest one, with its number at `+0xAD4` of the pass. First comes its clear and then its draws, through `0x1FEEB00`.
- `0x1FEC930` records a pass. One with fewer than 512 draws goes into the list it is given, which ends behind it where the byte at `+0xAD8` of the pass is set. A longer one is cut into up to four pieces, each a job with a list of its own that opens and ends it. The fifth value of `0x1FEEB00` is the first draw of a piece, the sixth the one behind its last, the tenth says whether it is the last piece and the eleventh whether the list is its own.

## Where a picture lies

- `0x1FB07E0` sets the pictures up once a frame, in a loop from `0x1FB1A90` to `0x1FB30CC`.
- One call in it, at `0x1FB1E03` through the thunk `0x16305B` to `0x1FB5B50`, works out all of one picture's place. It takes the corners of the part of the view the picture serves, lays a ball around them, rounds the ball's size up to a sixteenth of a metre and moves its middle in whole texels. So a picture never changes its width, and its middle runs ahead of the camera and swings with it.
- The call hands back the view, two matrices, the corners of the box, the distance up to which the picture serves, and a scale and an offset. The pass, the culling and the values for the lighting are all made from these.
- The lighting finds a picture by its scale and offset against one matrix all pictures share, `ShadowMatrix` in `frameData`, which is made anew each frame. The function at `0x1FA7280` takes two corners of a picture's box into the shared space. The offset is the first one with its sign turned, and the scale one over the way to the second. So an old picture's two corners in the world give its right numbers in any frame. The shared matrix lies in memory with its shift in the last row and goes to the card turned over, `0x955C60`.
- With a headset or the game's stable option a picture lies around the camera instead, through the third value of the same call.

## How the lighting reads them

The program picks a picture by the distance of a pixel from the camera alone. Where the pixel then falls outside the picture's box, it counts as lit, with no look at the next picture. So an old picture is only right while its box still holds the whole part of the view it serves.

## What is left out

- The card culls what stands still by a grid of 64 by 64 squares for each picture, made from the depth of the frame before. A thing is drawn only where its shadow can fall on something the camera saw, with half a metre to spare. `0x1FC4550` fills the numbers for it, the switch at `+0xBC` and the room to spare at `+0xC8`, and a byte of the renderer at `+0x8260` turns it off altogether.
- Only the main camera counts for that grid. So the mirrors miss shadows today. With the switch off, the main picture changes by no more than between two runs of the same frame, and 2.8 percent of the mirror's pixels do change.
- A picture that is used for longer than one frame has to be drawn with the switch off, since the camera sees new places by then.

## What moves and what stands still

- What the card counts and culls, roads, houses, plants, parked cars and the crowd, is drawn with ExecuteIndirect. What is placed anew each frame, traffic cars, walkers and near people, is drawn one by one with DrawIndexedInstanced. Every traffic car of both frames that stood in the pass of moving things is drawn the second way.
- In the forest 3.1 million triangles of the shadows are of the first kind, in traffic 2.8 million. The second kind has 66,000 and 81,000, and few of them are cars.
- The crowd is of the first kind though it moves its arms, and so are plants in the wind.

## What keeping them wins

| Time of all three pictures | Forest | Traffic |
|---|---|---|
| The game's own | 1.28 ms | 1.00 ms |
| Without what stands still | 0.03 | 0.03 |
| Kept and copied back in, with what moves on top | 0.14 | 0.16 |
| Kept in a picture beside it and put together at the end | 0.15 | 0.17 |
| All drawn with the switch off | 1.86 | 1.51 |

Both ways of keeping gave the game's own three pictures back bit for bit in both frames, 6 of 6. Putting a kept picture back costs 0.04 ms at 1,024 texels a side, 0.14 at 2,048 and 0.53 at 4,096, and a copy 0.03, 0.10 and 0.37.

The lab's scripts are `still.py`, `recv.py`, `keep.py`, `keep2.py`, `keepone.sh`, `keepcmp.py`, `shadowms.py`, `widepic.sh` and `widecmp.py` in `logs/lab`. The first plays of a frame cull by an older grid, so a picture is kept from the tenth play on.

## Keeping them, built and dropped

BUILD-051 kept the shadows of what stands still for three to six frames. The owner drove it once, on 2026-12-26 from 19:35 to 19:39, `logs/shadows-1-20261226`, with the fix in turns of 4 s.

| | Without | With |
|---|---|---|
| Frames a second | 70.8 | 72.3 |
| Slowest hundredth | 52 | 53 |
| Time of a frame | 14.12 ms | 13.83 ms |

- Turn against turn it won 0.29 ms, somewhere between 0.17 and 0.41, `logs/tools/turnsure.py`. The estimate from the lab had been 0.4 to 0.6. The card held every frame of that drive, and the game's own thread alone would have given 85 fps.
- Of 39,876 pictures 30,543 were kept, 8,866 drawn anew in their turn and 354 for the camera. No crash, and the owner named no fault.
- He had set one test and a large gain as the mark, so it was taken out again. The code lies as patches in `logs/dropped/still-shadows`, on top of 889ce57, with all gates green.

How it worked, for whoever takes it up again.

- At the placing it lets the game's function answer first, and so knows where the picture would lie. A feature then says whether the kept one is used, the picture is drawn anew or the game has its own way.
- For a kept picture it hands back the old matrices and corners with numbers for the lighting in this frame's space. For one drawn anew it calls the game's function once more for 1.04 times the distance, which lays a box 4 percent larger, and puts the distance the picture serves back.
- Behind `0x1FC4550` it turns the switch at `+0xBC` off for the pictures it looks after.
- In the recording, `pass_draws` tells it of the targets, of each draw by its way and of the end of a list. What stands still goes into the mod's texture, which has the game's size and format, and is left out where the picture is kept. Behind the last draw one triangle draws the mod's depth into the game's picture where it is greater.
- Whatever goes wrong on the way leaves the draws to the game, from whichever place its pass was given, so the picture is whole.
