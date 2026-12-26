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
- The qualities are tables filled at `0x1FD99C0`, each with the distance, the blend, the bias and the size of its slices. They go from 1,024 over 2,048 to 4,096 texels a side.
- All of them are drawn anew in every frame. Each is a pass of its own of kind 6 in the list of passes, first its clear and then its draws, which several threads may record in parts through `0x1FEEB00`. The fifth and sixth value of that function are the first draw of a part and the one behind its last.

## Where a picture lies

- `0x1FB07E0` sets the pictures up once a frame, in a loop from `0x1FB1A90` to `0x1FB30CC`.
- One call in it, at `0x1FB1E03` through the thunk `0x16305B` to `0x1FB5B50`, works out all of one picture's place. It takes the corners of the part of the view the picture serves, lays a ball around them, rounds the ball's size up to a sixteenth of a metre and moves its middle in whole texels. So a picture never changes its width, and its middle runs ahead of the camera and swings with it.
- The call hands back the view, two matrices, the corners of the box, the distance up to which the picture serves, and a scale and an offset. The pass, the culling and the values for the lighting are all made from these.
- The lighting finds a picture by its scale and offset against one matrix all pictures share, `ShadowMatrix` in `frameData`, which is made anew each frame. The function at `0x1FA7280` turns a picture's matrix and the shared one into scale and offset, so an old picture gets its right offset from the same function.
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
