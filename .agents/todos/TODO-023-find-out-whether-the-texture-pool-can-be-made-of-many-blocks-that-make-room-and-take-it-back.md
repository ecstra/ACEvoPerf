---
name: TODO-023-find-out-whether-the-texture-pool-can-be-made-of-many-blocks-that-make-room-and-take-it-back
kind: todo
description: the texture pool as many blocks of 64 MB behind the game's own tile numbers could give some back for a graphics change or another program without loading everything again
updated: 2026-12-24
links: [build-specs/BUILD-028-the-texture-pool-takes-what-the-card-has-left.md, docs/systems/directstorage-and-video-memory.md, bugs/BUG-006-the-graphics-card-hangs-when-the-game-leaves-fullscreen-at-a-lower-resolution.md]
author: ecstra
editor: ecstra
status: open
by: agent
area: memory
born: 2026-12-24
---

## What

The owner on 2026-12-24 at 20:51. "And rework the box itself rather than "just make it big"? wont that work? Risky yeah, but might pay off."

The texture pool is one piece of 1.2 GB. It is there whole or not at all, so it can never use the room a graphics change needs for half a second, some 700 MB on the reference laptop. BUILD-028 took that room and the frame rate fell. A pool of many blocks could use that room while driving and give it back for the moment it is needed.

What is known.

- The game hands out tiles by their number, 0 to the pool's size, and maps them to a texture through one function, `0x2083970`. It gets a list of ranges of 24 bytes, the kind, the first tile's place in bytes at `+0x08` and how many at `+0x10`, and the heap's object, whose `ID3D12Heap` is at `+0x08`.
- Two places call it with the pool, `0x1EB133C` for taking all tiles away and `0x21AECEB` for a load. So the mod can split a list by block there and hand each part on with the block's own heap. The game's numbers and its list of free tiles stay as they are.
- A small program showed on the same day that memory evicted before the new renderer is made keeps the card below its budget, and that nothing lands off the card then.
- The game waits for all loads and for the card before it builds a renderer, `0x8FC31E` and `0x8FC327`.

What is open.

- **Loads that start in between.** A loading thread may put a texture into a block that is evicted. Only blocks whose tiles are all taken can be evicted, so no new load gets a tile there. Whether a texture that is freed in between gives such a tile back at once has to be read.
- **The old renderer stays for three frames** after the new one is built, and those frames need every block. The game itself empties its queue to free right after a new renderer where it makes a new pool, `0x1EF376A`. Doing the same at every change is close to what hung the machine in BUG-006, where the queue was emptied before the new renderer was built. It needs the owner's word and tries with leaving fullscreen.
- **What 20 blocks cost.** A load whose tiles lie in several blocks takes several calls. How many that are has to be counted from a recording.
- **Proton.** Evicting does nothing there, as far as is known. The pool would have to stay at its size of today.
- **Other programs.** With less room free a browser or a recorder pushes the game over its budget sooner, TODO-021. With many blocks the pool can follow a budget that falls, by dropping the textures in one block at a time. How the game's own dropping can be told which has to be read.

What was read and measured on 2026-12-25.

- **The owner's order for it**, at 08:22. "Now we rehaul the box or if that doesnt work, come back to this point and upgrade the box properly unlike last time. And if even that doesnt work, we come back and continue the rest and keep box for last." The point to come back to is `0.5` at 16750c4, with its player build in `logs/player-16750c4`.
- **The mod can choose where a tile lies.** The game takes its numbers one at a time, `0x1EA042D`, and gives them back at two places, `0x1EA04FD` for a load that is called off and `0x1EA3E2A` for the tiles of dropped levels once the card is done with them. A number means nothing until it is mapped, which `0x21AECEB` does for a load. So behind each number the mod can keep a place of its own in one of the blocks and leave the game's numbers and counts alone.
- **What it costs**, 500 loads of each size in a small program, `logs/tools/box_measure.rs`, in microseconds of the processor for each load.

| Tiles of a load | One heap, scattered as the game does | 27 blocks, scattered | 27 blocks, side by side in one |
|---|---|---|---|
| 4, RTX 3060 Laptop | 101 | 343 | 72 |
| 14 | 154 | 1,091 | 72 |
| 256 | 1,115 | 4,324 | 198 |
| 4, Radeon of the same laptop | 122 | 102 | 55 |
| 14 | 170 | 328 | 33 |
| 256 | 3,766 | 4,133 | 234 |

- A drive has 34 to 45 loads a second, 295 in the most, with 4 tiles in the middle one and 256 at most, `logs/tools/box_loads.py`. So blocks need the mod's own choice of places, and with it a load costs less than it does today.
- **The old renderer can go sooner than three frames.** Where the game makes a new pool it waits for the card and empties its queue of memory to free right after the new renderer is built, `0x1EF376A`, before the first frame. The mod could have it do the same at every graphics change. BUG-006 came from doing so before the new renderer was built.
- **Memory that is moved away keeps what it holds.** `Evict` and `MakeResident` work on whole blocks. So for the build of the new renderer a few blocks could make room and come back after it with every texture in them, with nothing loaded again.
- Loads can start while the new renderer is built, since the sizing waits for loads a second time, `0x1EF375A`. They must get places in blocks that stayed.
- **Three graphics changes in the small program**, once for each way, with 2,000 MB for models and the rest, a renderer of 700 MB and a pool of 2,048 MB, on a budget of 5,050 to 5,160 MB. A round reads 16 MB from each part, about as a frame touches them all.

| Way | Most in use at the change | A round before | A round after 1, 2 and 3 changes | The change takes longer by |
|---|---|---|---|---|
| One heap, as the game does it | 5,475 MB | 5.3 ms | 5.4, 7.9 and 7.2 ms, a part of the new renderer off the card | nothing |
| One heap, moved away and brought back | 3,427 MB | 5.4 ms | 5.3, 5.4 and 5.5 ms | 190 to 330 ms |
| Blocks of 64 MB, 15 or 16 moved away | 4,515 MB | 5.4 ms | 5.3, 5.4 and 5.4 ms | about 40 ms |

- Every block held what it held before. With a pool of 1,728 MB no way slowed down, since the 5,155 MB of the change still fit the card, and moving away cost nothing there. Windows moves only what it needs the room for.
- **Another program that takes 1,900 MB** slowed all ways alike while it ran, with the pool off the card in part. After it the one heap came back at once and everything stood still for 110 and 124 ms. The blocks came back bit by bit, over more than 5 s, with no stop over 25 ms. Each was run once.
- **How well the places work**, played on paper with the loads of two drives in a box 81 to 100 percent full, `logs/tools/box_places.py`. A load of up to 16 tiles needs 1.0 to 1.4 runs in 1.0 blocks, one of 65 to 256 tiles 19 to 25 runs in 1.9 blocks.
- So the box of blocks is worth building, BUILD-032.

It comes after the room that is wasted inside the pool, BUILD-029 with about 190 MB and BUG-022 with 280 MB. Both make textures sharper with no more memory in use and no risk of this kind. What is still blurry then says how much a larger pool is worth.

## Done when

- What is open is read from the game's code and the recordings, and a small program with 20 blocks goes through a graphics change with loads in between.
- A build spec stands for the owner's ack, or this is closed with the reason it cannot work.
