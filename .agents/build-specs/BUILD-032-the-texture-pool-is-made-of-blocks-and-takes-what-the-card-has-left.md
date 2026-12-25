---
name: BUILD-032-the-texture-pool-is-made-of-blocks-and-takes-what-the-card-has-left
kind: build-spec
description: the texture pool as blocks of 64 MB in which the mod picks each tile's place, moved aside while a graphics change builds the new renderer, so it can be some 500 MB larger without the slow frames of the last try
updated: 2026-12-25
links: [todos/TODO-023-find-out-whether-the-texture-pool-can-be-made-of-many-blocks-that-make-room-and-take-it-back.md, docs/systems/directstorage-and-video-memory.md, bugs/BUG-006-the-graphics-card-hangs-when-the-game-leaves-fullscreen-at-a-lower-resolution.md]
author: ecstra
editor: ecstra
status: draft
branch: feat/a-texture-pool-of-many-blocks
born: 2026-12-25
---

## Goal

The textures' pool is one piece of 1,224 MB on the reference laptop while 845 MB or more of the card's budget lie free, and 1,433 MB at most on any card. A larger one was tried on 2026-12-24 and left the card slower after a graphics change. After this the pool is made of blocks, takes what is really left, and comes through a graphics change with every texture and the frame rate it had.

## Behaviour

- The pool is made of blocks of 64 MB in place of one piece. The game goes on handing out its tile numbers and counting them. Behind each number the mod keeps the place where the tile really lies.
- A load gets places side by side in one block where there is room for that, and in as few runs and blocks as it can otherwise. A place is free again when the game gives its number back.
- **At a graphics change**, once the game has waited for all loads and for the card, the mod lets Windows move the blocks aside, all but the few with the most free places. The new renderer is built in the room that makes. Then the game's own emptying of its queue frees the old renderer, as the game does itself where it makes a new pool, and the blocks come back before the first frame.
- A load that comes in between gets a place in a block that stayed. Where none has room, a block comes back first.
- The pool's size follows the rule of BUILD-028, what is left after the models and the rest, with the budget no more than about 90 percent in use, and 6,144 MB at most, the largest size the game knows. On the reference laptop that is about 1,750 MB. It is never less than the game's own.
- It is built in two steps, each with its own launch. First the blocks at today's size, where nothing may look or run differently. Then the larger size.
- One log line says how many blocks there are, and one at each graphics change how many moved aside and how long that took. The summary says how many loads there were and in how many pieces they lay.

## Edge cases

- A pool that is nearly full. A load of 256 tiles is cut into some 20 runs in two blocks then, which still costs less than it does today.
- A load that is called off before it was mapped. Its number has no place yet, so nothing is freed.
- A new pool at another size, as the game makes at a change of 100 MB or more. All places are forgotten with the old blocks and new ones are made. The mod's own ground comes in again, as since BUG-026.
- The end of the game, and a renderer that goes for good. The blocks go with the pool's object.
- Memory for a block that cannot be had. The pool is made as the game has it, in one piece, with one line.
- A resolution or a monitor change, and leaving fullscreen. That is where BUG-006 hung, after a fix that freed the old renderer before the new one was built. Here it is freed after. The launch tries it on purpose, last, with the owner told beforehand.
- 6 to 24 GB, NVIDIA, AMD and Intel. Blocks and moving them are plain Direct3D 12. A 12 or 24 GB card gets up to 96 blocks.
- 1440p and 4K. The new renderer may be twice as large. All but a few blocks may move aside, so there is room for it on a 6 GB card too.
- Proton. Moving aside does nothing there, as far as is known. The pool is made of blocks and stays at the game's own size, with one line that says why.
- Another program that takes video memory. Windows can move a few blocks in place of the whole pool. In the small program that turned stops of 110 to 124 ms into stops of 25.
- A game build whose bytes differ. The game's own pool stays, with one line.

## Out of scope

- A pool that grows and shrinks while driving. The blocks make it possible, and it needs a way to empty one block first.
- Frame rate. The room makes textures sharper.

## Decisions

- **Is this the best method?** What stopped the larger pool was measured, a new renderer that did not fit beside the old one and ended up off the card. The ways through it were compared in a small program on 2026-12-25, with the numbers in TODO-023.
  - One piece moved aside whole works too, and is the way back if the blocks fail. It adds 190 to 330 ms to a graphics change where blocks add about 40, and loads that come in between would have nowhere to go.
  - Moving the old renderer aside instead was weighed. Its parts lie among others the new one needs, and it is nearer to what hung the machine in BUG-006.
  - A smaller pool that leaves room for two renderers is what the game does today.
- **Blocks with the game's own places** were measured and lose. The game scatters a load over the whole pool, so each would need 4 to 27 calls in place of one and up to 7 times the processor time. With the mod's places a load costs less than it does today, 72 microseconds for the 154 of a load of 14 tiles.
- 64 MB for a block was taken over 128. Fewer places lie idle beside a load in between, and the stop is shorter when Windows moves one.
- **The weakest point** is freeing the old renderer right after the new one is built, at every graphics change. The game does that itself, and only where it makes a new pool. If a try with leaving fullscreen shows any trouble, the blocks stay and the pool goes back to its size of today.
- The second weakest is the table of places. A tile whose place is given out twice would show one texture inside another. The tests play recorded loads and random ones against it, and a development build checks the table while driving.

## Proof

- Tests of the places, that no two numbers share one, that all come back, and that a load is cut as little as said, one of them with random loads and drops.
- Tests of the split of a mapping by block, against a made up card and against Windows' software graphics card.
- `brain gates` green after each of the two steps.
- **The first launch**, blocks at today's size. A pass of the replay with the same frame rate, memory and pictures as `logs/people-1-20261224/`. Free roam with two changes of the DLSS setting and one of supersampling. Last, 1280 by 720 in fullscreen and leaving it.
- **The second launch**, the larger size. The same, with the card's work a frame no higher after the changes than before, and pixels short of detail near 1 of 100.
- What only other machines can show is AMD, Intel, Proton and cards of 8 GB or more, TODO-018.

## Changes

- 2026-12-25, 08:47. The owner asked whether this is the best way, and the answer from the measurements is no, not now. It works in the small program. It makes no frame faster, and on the reference laptop it would sharpen about 0.7 of 100 pixels for the risk named under Decisions. The numbers are in TODO-023. The advice to him is to set this aside, let the single pool grow on cards from 8 GB on with room left for a second renderer, and go on with his list. The spec stays a draft until he decides.
- **Set aside on the owner's word at 08:50.** "Yeah sure, Lets keep it asside for now and continue with the others then. Keep the box for last. perhaps we find something on the way". No mod code was written for it.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | pending |
| 2 | The places in the game with their bytes, and what else reads the pool's memory | | agent | pending |
| 3 | The table of places, tests first | | agent | pending |
| 4 | The blocks, the split mapping and the giving back, tests first | | agent | pending |
| 5 | Moving aside and coming back at a graphics change, tests first | | agent | pending |
| 6 | The docs and the gates green | | agent | pending |
| 7 | The owner's first launch, at today's size | | agent | pending |
| 8 | The larger size, tests first, and the gates green | | agent | pending |
| 9 | The owner's second launch | | agent | pending |

