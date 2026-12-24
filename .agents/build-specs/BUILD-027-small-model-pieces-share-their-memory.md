---
name: BUILD-027-small-model-pieces-share-their-memory
kind: build-spec
description: the vertex and index buffers of models up to 256 KB share blocks of 4 MB instead of taking 64 KB slots of their own, which gives back about 240 MB on every card
updated: 2026-12-24
links: [docs/research/where-the-video-memory-goes-2026-12-22.md, docs/systems/directstorage-and-video-memory.md, bugs/BUG-004-the-terrain-shows-through-the-road-in-free-roam.md, bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md]
author: ecstra
editor: ecstra
status: draft
branch: feat/small-model-pieces-share-memory
born: 2026-12-24
---

## Goal

Every vertex and index buffer of a model takes whole slots of 64 KB, however small it is. In free roam 1,083 MB of video memory hold 622 MB of data that way. The game counts the full slots against its budget for models, so the budget runs full while a good part of it is empty. After this the small pieces that the card only reads share their memory, and about 240 MB come back in free roam and on a race track alike.

## Behaviour

- A vertex or index buffer of a model, up to 256 KB and only read by the card, gets a place inside a shared block of 4 MB. The places start at multiples of 256 bytes. Everything larger, and everything the card writes to, stays as it is.
- The blocks are made with the game's own function, in the game's own memory for models, so its counts and limits go on working. The game's count for models holds the blocks alone, so its budget sees what is really taken.
- The game works with such a buffer in four small functions, and the mod adds the place inside the block in each.

| Function | What the mod adds |
|---|---|
| Making a buffer, `0x2078C00` | Gives a place in a block in place of a buffer of its own |
| Its address for drawing, `0x207FA20` | The block's address plus the place |
| Filling it, `0x2078260` | The place is added to where the data goes |
| Its change of state, `0x2089550` | A block always goes back to the common state, from which the card may read it in any way |

- Giving a buffer back, `0x206D000`, frees its place. The place is used again only once the frames that may still draw from it are done. A block goes back to the game when its last piece is gone.
- One log line says the small pieces share memory, or why not. The summary at exit says how many pieces shared how many blocks at most and how much that saved.

## Edge cases

- A graphics change, where the game builds a new renderer beside the old one. A block belongs to the renderer it was made for and goes with its last piece, so the two never share one.
- No memory for a new block. The piece gets a buffer of its own, as today.
- Two pieces of one block filled in one go. Their changes of state name the same block, so the second one is left out.
- Many pieces freed at once, at the end of a session. Freeing costs the same however many there are.
- Pieces made and freed on several threads at once. One short lock of the mod's own guards the list of places, and no call into the game or Direct3D is made while it is held.
- A long drive with thousands of loads and drops. In 6,000 random swaps over the captured sizes the blocks held 1.07 to 1.08 times their data.
- NVIDIA, AMD and Intel, and Proton. A place inside a buffer is plain Direct3D 12 and needs no driver feature. The 64 KB slots are Direct3D's own rule, so the gain is the same on each.
- A card with 8 to 24 GB. The memory is saved there too, though it may not be short.
- A game build whose places or bytes differ. Nothing is changed, with one line.

## Out of scope

- The pieces the card writes to, people and other models that bend, about 160 MB more in free roam. Their states change every frame, so they need a look of their own once this one has proven itself.
- The bigger texture pool that uses what this gives back. It is the next piece of the video memory work.
- The roads' own order, BUILD-026. With the budget no longer full it should matter less, and it is still wrong.

## Decisions

- **Is this the best method?** The waste was counted in the capture of 2026-12-22, 6,014 buffers of this kind with 435 MB of data in 714 MB of memory in free roam and 5,446 with 205 in 463 MB at the Nürburgring. Shared blocks up to 256 KB give back 252 and 242 MB of it, on paper and after 6,000 swaps.
- Buffers made on their own instead of in the game's pool were the plan of 2026-12-22. Windows then packs them in 4 KB pages, 370 MB for all kinds. Each takes about 27 times as long to make, 0.2 ms, which may hitch while driving, Windows has thousands more pieces to keep track of, and Proton gains nothing.
- Direct3D's tight alignment was weighed. It needs a newer Direct3D runtime shipped with the mod and a driver that knows it, so some cards would get nothing.
- One block for each model level was weighed. It saves 202 and 186 MB, less than shared blocks, and has to change the function that builds the levels.
- A larger share of the memory for models was weighed. It hides the waste and takes the room from the textures.
- **The weakest point** is a part of the game that uses such a buffer without the four functions. It would read the wrong place, and a model would show torn or as another one. Every use of these buffers in the exe is read before the code is written, and the proof compares the pictures of a whole replay.

## Proof

- Tests of the places, that no two overlap, that freed ones join up again, that a place waits for its frames, and that a block goes with its last piece.
- Tests of the four stubs against made up buffers.
- `brain gates` green.
- A pass of the replay without and with it. Video memory in use falls by at least 200 MB, the mesh streamer holds nothing back, the frame rate is the same, and the pictures differ no more than two passes of the same build do.
- A drive in free roam, a graphics change while in it, and a race track.
- What only other machines can show is AMD and Intel, TODO-018.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | pending |
| 2 | Every use of these buffers in the exe read, and the places and bytes of the four functions | | agent | pending |
| 3 | The list of places and blocks, with its tests | | agent | pending |
| 4 | The stubs and the feature's crate, its log line and its summary | | agent | pending |
| 5 | The docs | | agent | pending |
| 6 | The gates green | | agent | pending |
| 7 | The owner's passes, drive and race track | | agent | pending |

