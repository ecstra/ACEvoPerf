---
name: the-free-roam-ground
kind: doc
description: how the game places, culls and stores the free roam terrain, read from the 0.10.2 exe and package, with every address the hidden ground work needs
updated: 2026-12-24
links: [docs/research/free-roam-frame-capture-2026-12-22.md, docs/ops/reading-the-game-s-code-and-memory.md, build-specs/BUILD-017-hidden-ground-is-no-longer-drawn.md, build-specs/BUILD-021-load-only-the-ground-near-the-car-so-the-texture-pool-has-room-for-sharp-textures.md]
author: ecstra
editor: ecstra
---

# The free roam ground

Read on 2026-12-22 from the 0.10.2 exe, stamp `0x6B22C5E3`, and its package. Only the free roam world, `eifel`, has this ground.

## The tiles

- One terrain object owns one mesh, `terrainTile`, a grid of 64 by 64 cells, and draws up to 512 instances of it. Its constructor is `0xC7DF30`. It gives the mesh a box from 0 to 1,000 m high and as wide as the smallest tile.
- `0xC9E900` runs once a frame. It walks the detail levels, picks the tiles around the camera and fills four lists, one entry a tile. The position in metres with a height of zero, a rotation of zero, a scale of 2 to the power of the level on all three axes, and 16 bits with the level in the low byte and the square's number in the high one.
- At `0xCA1442` it hands the lists to `0x20D8270`, which packs them into the instance format of 32 bytes. That is the only call to it in the exe. The builder is in `rcx`, 1.0 in `xmm1` and two optional values in `r8` and `r9`. The count is at `[rsp+20h]` and the positions at `[rsp+28h]`. The rotations at `[rsp+30h]`, the scales at `[rsp+38h]` and the 16 bits at `[rsp+48h]` are each a pointer to a pair, the list and a flag that says it is there.
- The vertex shader takes each corner's height from exactly one texel of the tile's own level, with no smoothing and no blending into the next level. It reads neither the instance's height nor its vertical scale, so both can carry the real lowest point and range for the culling alone.
- The mod's `acevo-ground` stands at that call through `ground_tiles` in `acevo-hook`. It writes the lowest point less a metre into the tile's height, and the range with a metre more on either side, over 1,000, into its vertical scale.

## How it picks a piece and its detail

Read on 2026-12-23 from the same exe and from the shaders of the captured frames.

- `0xC9E900` goes from the finest level to the coarsest, 10 by 10 pieces a level around the camera. The finest pieces are 32 m wide, so they reach about 160 m.
- A level's window reaches four pieces to each side of the camera and out to whole groups of four, from `floor((c - 4w) / 2w) * 2` to `ceil((c + 4w) / 2w) * 2 - 1` on each axis, with `w` the piece's width and `c` the camera. So the four pieces of a coarser one are always asked about together.
- For each piece, a covered one too, it asks at `0xC9FB93` through `0x1EA4B30` which level of the square's heights is loaded, and at `0xC9FC23` the same for the square's picture. A piece whose level is not there is skipped. The levels loaded count from the coarsest, 0 to 4, and -1 is none. The heights' texture is in `rcx`, the piece's level in `r14d`, and its place among those of its level in `r15d` and `[rbp-70h]`.
- **A drawn piece marks the place of its coarser piece as covered**, and the coarser one is then skipped. So where one of four finer pieces is drawn and another is not, a hole is left. The game never meets that, since the four always lie in one square and a level is loaded for a whole square.
- Only the ground's two vertex shaders read the heights. They take the level from the low byte of the instance's 16 bits, and read from one texel before to two past each corner.
- Each texture has six views, one for each of its five levels to start at and one that follows the loaded level. The ground's shaders always get the one that starts at the finest, so its level numbers are those of the file.
- The game leaves these textures in the common state and writes no barrier for them.
- `0x1EA7790` loads a level. It takes a list of blocks from the pool at `0x1EA02D0`, maps them one by one and reads the whole level from the file.
- `0x1EA3500` drops levels. It gives their tiles back to the pool and maps nothing anew, so a block the game let go of stays mapped until another takes its place.
- A game texture holds its memory at `+0x60`, and that the card's own texture at `+0x10`, which is how the game's mapping call at `0x2083C76` takes it.
- In the captured frame the 100 finest pieces read 49 of the 1,156 blocks of their level. Over random places the two finest levels need 7.6 MB on average and 10.2 at most, and the game loads 127 MB on average and 361 at most.

## How the mod brings in the finest detail

From BUILD-021, in `acevo-ground` and `ground_detail` of `acevo-hook`, under the name `ground-detail` in the log.

- The game loads the heights up to the third finest level, 120 tiles a square, and is held there at its own load. The mod brings in the two finest by block, 64 KB each, into 200 places of its own, 12.5 MB outside the texture pool.
- It answers the game's asking at `0xC9FB93`. The four pieces of a coarser one always hear the same, and a yes needs the coarser one's level to be there too. `detail.rs` has these rules, and `detail/cover.rs` plays the game's own walk over them at thousands of places, where every spot must be drawn exactly once.
- A thread of the mod's own reads the blocks from the package. Up to 8 a frame go on the card at the end of a frame, `0x1F1CDBB`, on the queue the game draws with. All lists of that frame are on the queue by then, so a frame never reads a block that is half there.
- A block nobody asked for in the last 4 frames may give its place away, the one unused the longest first. It is not unmapped, as the game does not either. Once nobody has asked for 3,600 frames all blocks and the memory go back.
- Where the game makes its texture pool anew, at a graphics change, it takes every tile off every texture, the mod's blocks too. The mod counts the new pools and brings all blocks in again, from the first question after one on (BUG-026).
- After three failures in a row, or where the game's texture is not laid out as known, the mod steps aside for the session. It answers no first, waits until the card is done with its last blocks, and only then lets the game load whole levels.
- What it needs does not change with the resolution or the card, 7.6 MB on average and 164 blocks at most.

## How a square goes

- `0xC9E900` is a job of its own, `0x9E37F0`, that a helper runs once a frame for 1.7 ms, and the game's own thread waits for it at `0x9D7839` before it hands out the passes.
- Between `0xCA1C83` and `0xCA1D31` it drops a square that is no longer near. It takes the square out of its tree of all and calls `0xC82FB0` to delete what the square holds, which lets go of ten shared things one after the other.
- The first of them, at `+0xA0`, is the `FileBuffer` of the file the square came from, a plain block of memory. Giving it back to Windows took 7 to 24 ms while driving, some twice a minute, and the frame waited. Since BUILD-048 `acevo-old-ground`, through `old_ground` in `acevo-hook`, takes that share out at `0xCA1D1F` and gives it up on a thread of its own.

## Why it is never hidden

- `0x212A650` fills the entry the culling shader reads. At `0x212A9D0` it compares the mesh's kind with 5, which the constructor gives the terrain alone, and writes zero for may be hidden. Every other mesh takes a flag of its own there, which the terrain's constructor sets too.
- The bytes are `83 7F 30 05 74 09`. The mod replaces the last two, the jump, with instructions that do nothing, so the ground takes the way of every other mesh.

## The heights

- Each square of 2,048 m has a file `content\tracks\eifel\generated\terrain\splatmap_<x>_<z>.texturemips`, named by the square's place, 230 in all and 102,629,376 bytes each. It is stored plain, as every `.texturemips` is.
- It holds 8 levels of an `R32_UINT` texture of 4,352 by 4,352 texels, finest first. A level is cut into blocks of 128 by 128 texels, 64 KB each, row by row. The levels are 34, 17, 9, 5, 3, 2, 1 and 1 blocks wide, which starts them at block 0, 1156, 1445, 1526, 1551, 1560, 1564 and 1565.
- The low 16 bits of a texel are the height in 1/64 m. A texel is half a metre at the finest level and twice as much at each next one.
- A border of 128 texels at the finest level, halved at each next one, lies before the square's own first texel. A tile reads 65 by 65 texels of the level it is drawn at.
- The `.texture` header beside each file is 3,209 bytes and the same for all 230. Some squares at the map's edge are blank, all zeros.
- The game loads one coarse level of these files into normal memory too, for its plants and its physics.

## How it was checked

On 2026-12-22 the ranges read from the package were held against the ones the replay of the owner's free roam frame read from the heights on the graphics card. Of its 514 tiles 502 were the same to the last bit. In the other 12 the card held zeros where the game had not loaded a block yet. The mod's own code gives the package's ranges for all 514, and `cargo test -p acevo-ground -- --ignored` repeats that with `ACEVO_GAME_DIR` naming the game folder and `ACEVO_TILE_RANGES` a CSV of ranges.
