---
name: BUILD-027-small-model-pieces-share-their-memory
kind: build-spec
description: the vertex and index buffers of models up to 256 KB share blocks of 4 MB instead of taking 64 KB slots of their own, which gives back about 240 MB on every card
updated: 2026-12-24
links: [docs/research/where-the-video-memory-goes-2026-12-22.md, docs/systems/directstorage-and-video-memory.md, bugs/BUG-004-the-terrain-shows-through-the-road-in-free-roam.md, bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/small-model-pieces-share-memory
born: 2026-12-24
done: 2026-12-24
---

## Goal

Every vertex and index buffer of a model takes whole slots of 64 KB, however small it is. In free roam 1,083 MB of video memory hold 622 MB of data that way. The game counts the full slots against its budget for models, so the budget runs full while a good part of it is empty. After this the small pieces that the card only reads share their memory, and about 240 MB come back in free roam and on a race track alike.

## Behaviour

- A vertex or index buffer of a model, up to 256 KB and only read by the card, gets a place inside a shared block of 4 MB. The places start at multiples of 256 bytes. Everything larger, and everything the card writes to, stays as it is.
- The blocks are made with the game's own function, in the game's own memory for models, so its counts and limits go on working. The game's count for models holds the blocks alone, so its budget sees what is really taken.
- The game works with such a buffer at six places, and the mod adds the place inside the block at each.

| Where | What the mod adds |
|---|---|
| Making a vertex or an index buffer whose data is at hand, the calls at `0x1E946C0` and `0x1E92355` | Gives a place in a block in place of a buffer of its own |
| Its address for drawing, `0x207FA20` | The block's address plus the place |
| Filling it, the DirectStorage requests at `0x21AF3AC` and `0x21AF8FB` | The place is added to where the data goes |
| Giving it back, `0x206D000` | Frees its place |

- A place may be used again as soon as the game gives it back, as the game's own memory is today. By then the game has kept the buffer for three frames after it was deleted. A block goes back to the game when its last piece is gone.
- One log line says the small pieces share memory, or why not. The summary at exit says how many pieces shared how many blocks at most and how much that saved.

## Edge cases

- A graphics change, where the game builds a new renderer beside the old one. A block belongs to the renderer it was made for and goes with its last piece, so the two never share one.
- No memory for a new block. The game's own function raises its error, as it would for the piece today, and the game handles it.
- A piece the game fills through a list of commands. It gets a buffer of its own, since the list would change the state of the whole block while others are drawn from it. The loads through DirectStorage need no such change.
- Two loads into one block at once, or a load beside a frame that draws from the block. Direct3D allows both for buffers as long as they touch different bytes.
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
- Direct3D's tight alignment was tried on 2026-12-24 at the owner's word, "See if thats any better. if not, well do the sharing blocks." A test program outside the game made the 5,555 pieces of the capture up to 256 KB, 164 MB of data, in each way.

| Way | Takes | Made in | One piece |
|---|---|---|---|
| A slot each, as the game does | 448 MB | 41 to 86 ms | 0.004 ms |
| Memory of its own for each | 175 MB | 1,084 to 1,571 ms | 0.19 to 0.24 ms |
| Tight alignment, in heaps of 32 MB | 192 MB | 47 ms | 0.004 ms |
| Places in shared blocks | 168 MB | 23 to 30 ms | none |

- Reading 4,306 such pieces took the card 1.8 ms in each of the first three ways. Tight alignment needs Direct3D 1.618 or newer, and Windows' own, 10.0.26100.10068, does not know it on either card of the reference laptop. With 1.621 beside the program the RTX 3060 has it and the Radeon graphics with its driver of 2022 does not. Microsoft names AMD's driver 25.9.1 and only Intel's Arc B series and Core Ultra Series 2. So the mod would have to swap Direct3D for every player, and older cards and drivers would gain nothing. It would cover the pieces the card writes to in the same step, which is its one advantage. Source, https://devblogs.microsoft.com/directx/agility-sdk-1-716-0-preview-tight-alignment/.
- One block for each model level was weighed. It saves 202 and 186 MB, less than shared blocks, and has to change the function that builds the levels.
- A larger share of the memory for models was weighed. It hides the waste and takes the room from the textures.
- **The weakest point** is a part of the game that uses such a buffer without the places above. It would read the wrong place, and a model would show torn or as another one. Every use of these buffers in the exe is read before the code is written, and the proof compares the pictures of a whole replay.

## Proof

- Tests of the places, that no two overlap, that freed ones join up again and that a block goes with its last piece.
- Tests of the four stubs against made up buffers.
- `brain gates` green.
- A pass of the replay without and with it. Video memory in use falls by at least 200 MB, the mesh streamer holds nothing back, the frame rate is the same, and the pictures differ no more than two passes of the same build do.
- A drive in free roam, a graphics change while in it, and a race track.
- What only other machines can show is AMD and Intel, TODO-018.

## Changes

- 2026-12-24, 18:03. Reading every use of these buffers in the exe made the plan smaller. The data comes with DirectStorage requests, which the plan did not know, and those already carry a place in the buffer, always 0 until now. They need no change of state, so the state function is left alone, and so is the copying one.
- The mod waits for no frames of its own before it uses a place again. The game keeps each deleted buffer for three frames by itself, `0x1EAF5B0`, and its own allocator then gives the memory out at once.
- The uses were looked for from the four fields of a model's level that hold these buffers, through every function between `0x900000` and `0x2260000`. None takes the card's buffer out by itself, and none asks for it through a small function of its own.
- 2026-12-24, 18:16 to 18:42, the launch, `logs/pieces-1-20261224/`. A whole pass of the replay, 4.5 minutes of free roam, two graphics changes in it and two laps of the Red Bull Ring against 28 cars. No crash, and the owner reported no wrong model. Before is `logs/order-3-20261224/`, also without the car selection page.

| Measured | Before | Now |
|---|---|---|
| Video memory, replay for the speed | 4,252 MB, 4,358 at most | 4,036 MB, 4,127 at most |
| Video memory, replay for the pictures | 4,288 MB | 4,078 MB |
| Video memory, free roam | 4,349 MB | 4,111 MB |
| Seconds the models' budget held loads back, replay | 19 of 595 | 0 of 594 |
| The same in free roam | 17 of 137 | 0 of 258 |
| Seconds with a road piece short of its detail, free roam | 18 | 1 |
| Frame rate, replay | 72.0 | 72.0 |
| Slowest frame of 100 on average, replay | 48.3 | 47.9 |

- At the best moment 7,202 pieces shared 52 blocks, 336 MB less than a buffer for each.
- The Red Bull Ring ran at 86.5 fps, its slowest frames of 100 at 48.3, with the budget never full. The two drives in free roam ran at 65 to 68 fps, over different roads.
- The pictures differ no more than two older passes do, at the same seconds, in 152 of 153. The one at 1:52 is the dust of the crash in the forest, looked at side by side. So were five more, and all models are whole.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | done |
| 2 | Every use of these buffers in the exe read, and the places and bytes of the four functions | | agent | done |
| 3 | The list of places and blocks, with its tests | | agent | done |
| 4 | The stubs and the feature's crate, its log line and its summary | | agent | done |
| 5 | The docs | | agent | done |
| 6 | The gates green | | agent | done |
| 7 | The owner's passes, drive and race track | | agent | done |

