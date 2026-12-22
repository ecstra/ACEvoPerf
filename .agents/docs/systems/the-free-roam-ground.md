---
name: the-free-roam-ground
kind: doc
description: how the game places, culls and stores the free roam terrain, read from the 0.10.2 exe and package, with every address the hidden ground work needs
updated: 2026-12-22
links: [docs/research/free-roam-frame-capture-2026-12-22.md, docs/ops/reading-the-game-s-code-and-memory.md, build-specs/BUILD-017-hidden-ground-is-no-longer-drawn.md]
author: ecstra
editor: ecstra
---

# The free roam ground

Read on 2026-12-22 from the 0.10.2 exe, stamp `0x6B22C5E3`, and its package. Only the free roam world, `eifel`, has this ground.

## The tiles

- One terrain object owns one mesh, `terrainTile`, a grid of 64 by 64 cells, and draws up to 512 instances of it. Its constructor is `0xC7DF30`. It gives the mesh a box from 0 to 1,000 m high and as wide as the smallest tile.
- `0xC9E900` runs once a frame. It walks the detail levels, picks the tiles around the camera and fills four lists, one entry a tile. The position in metres with a height of zero, a rotation of zero, a scale of 2 to the power of the level on all three axes, and 16 bits with the level in the low byte and the square's number in the high one.
- At `0xCA1442` it hands the lists to `0x20D8270`, which packs them into the instance format of 32 bytes. That is the only call to it in the exe. The builder is in `rcx`, 1.0 in `xmm1` and two optional values in `r8` and `r9`. The count is at `[rsp+20h]` and the positions at `[rsp+28h]`. The rotations at `[rsp+30h]`, the scales at `[rsp+38h]` and the 16 bits at `[rsp+48h]` are each a pointer to a pair, the list and a flag that says it is there.
- The vertex shader takes the height from a texture and reads neither the instance's height nor its vertical scale. So both can carry the real lowest point and range for the culling alone.

## Why it is never hidden

- `0x212A650` fills the entry the culling shader reads. At `0x212A9D0` it compares the mesh's kind with 5, which the constructor gives the terrain alone, and writes zero for may be hidden. Every other mesh takes a flag of its own there, which the terrain's constructor sets too.
- The bytes are `83 7F 30 05 74 09`.

## The heights

- Each square of 2,048 m has a file `content\tracks\eifel\generated\terrain\splatmap_<x>_<z>.texturemips`, named by the square's place, 230 in all and 102,629,376 bytes each. It is stored plain, as every `.texturemips` is.
- It holds 8 levels of an `R32_UINT` texture of 4,352 by 4,352 texels, finest first. A level is cut into blocks of 128 by 128 texels, 64 KB each, row by row. The levels are 34, 17, 9, 5, 3, 2, 1 and 1 blocks wide, which starts them at block 0, 1156, 1445, 1526, 1551, 1560, 1564 and 1565.
- The low 16 bits of a texel are the height in 1/64 m. A texel is half a metre at the finest level and twice as much at each next one.
- A border of 128 texels at the finest level, halved at each next one, lies before the square's own first texel. A tile reads 65 by 65 texels of the level it is drawn at.
- The game loads one coarse level of these files into normal memory too, for its plants and its physics.
