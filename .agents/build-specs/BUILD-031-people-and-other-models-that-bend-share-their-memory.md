---
name: BUILD-031-people-and-other-models-that-bend-share-their-memory
kind: build-spec
description: people, birds and drivers take 458 MB in free roam where 300 would do, since each of their 4,100 small buffers takes a slot of 64 KB, a skeleton of five bones too
updated: 2026-12-24
links: [build-specs/BUILD-027-small-model-pieces-share-their-memory.md, docs/systems/directstorage-and-video-memory.md, todos/TODO-023-find-out-whether-the-texture-pool-can-be-made-of-many-blocks-that-make-room-and-take-it-back.md]
author: ecstra
editor: ecstra
status: draft
branch: feat/people-share-their-memory
born: 2026-12-24
---

## Goal

Models that bend, people, birds and the drivers of tractors, were left out of BUILD-027, since their buffers carry the mark that the card may write to them. In free roam 4,046 of them take 388 MB and hold 208 MB. After this they share memory as the others do, and about 160 MB come back in free roam, about 20 on a race track.

It makes nothing sharper by itself. While driving the card had 845 MB or more to spare in the four sessions of 2026-12-24, and the models were never held back. The textures are what is short, and their pool has a fixed size. So the room counts once the pool can use it, TODO-023, and before that for a graphics change, a larger picture and other programs.

## Behaviour

- **The meshes.** A vertex, skinning or shadow buffer of a model that bends, up to 256 KB, gets a place in a block of 4 MB as in BUILD-027. The blocks of these carry the same mark their pieces had, and no other piece lies in them.
- **The skeletons.** Each bending model on the map keeps two buffers of 16,384 bytes, room for 256 bones, for this frame and the last. Each gets a place in such a block too, where it takes a slot of 64 KB today.
- The game works with a skeleton at five more places, and the mod adds the place inside the block at each. The making at `0x1E942CE`, the two views for reading and writing as it is made, `0x1E943D1` and `0x1E943A5`, the same two after each copy, `0x1EAC21B` and `0x1EAC1EF`, and the copy itself, `0x1EAC0DA`.
- The log line of BUILD-027 and its summary count these pieces too.

## Edge cases

- Two skeletons of one block copied in one frame. The game sets the state of the buffer before each copy and back after it, one after the other in one list, so the block goes through the same states one copy at a time. All 75 of the captured frame lie in one list.
- A skeleton read on the card's second queue while another of its block is copied. Which queue reads them has to be read before the code is written, and the skeletons stay as they are if it is not the first.
- A mesh the card does write to, of which none was seen. The mark stays on its block, so writing stays allowed.
- The player's own car. Its parts are larger than 256 KB, or few, and nothing changes for most of them.
- A graphics change, no memory for a block, many threads and many pieces freed at once. As in BUILD-027, whose places these use.
- 6 to 24 GB, NVIDIA, AMD, Intel and Proton. The slots of 64 KB are Direct3D's own rule, so the gain is the same on each. On a card with much memory it is only room that is not short.
- A game build whose bytes differ. These pieces stay as they are, with one line, and those of BUILD-027 go on being shared.

## Out of scope

- The larger texture pool that uses the room, TODO-023.
- Room for only as many bones as a model has. The captured frame copied 64 to 8,512 bytes of the 16,384. It would give 25 MB more and needs the count at a place where the game does not hand it over.
- The two numbers of the card's list each skeleton takes and gives back in every frame it is drawn, which is what TODO-017 asks about.

## Decisions

- **Is this the best method?** The buffers were counted in the captures of 2026-12-22 and their use read from the same frames and the exe on 2026-12-24.

| Free roam, marked as written by the card | Pieces | Hold | Take | Sharing gives back |
|---|---|---|---|---|
| Skeletons | 1,856 | 29 MB | 116 MB | 85 MB |
| Skinning data | 730 | 35 MB | 68 MB | 28 MB |
| Vertices for shadows | 730 | 35 MB | 68 MB | 28 MB |
| Vertices | 730 | 109 MB | 136 MB | 17 MB |
| Recorded movements | 148 | 64 MB | 70 MB | none |

  - No list of either captured frame, free roam and the Nürburgring, writes to the meshes or changes their state, and no view for writing is made of them. They come from the same function as the others, `0x1E94620`, which only adds the mark.
  - Of the 1,856 skeletons 75 were copied in the captured frame. The rest belong to people who are on the map and out of sight.
- Making a skeleton only while its model is in sight was weighed. It would save as much, and the game's code for these models expects both buffers to stay.
- Buffers of their own instead of places in the game's pool, and Direct3D's tight alignment, were weighed in BUILD-027 and lose here for the same reasons, the time each takes to make and the cards that do not know it.
- Doing the texture pool first was weighed. It is what makes this room visible, and it is also the riskiest step left. With about 90 percent of the budget as the limit the pool could grow by some 360 MB today and by some 520 with this.
- **The weakest point** is the skeletons' state, which now belongs to a whole block. It holds as long as all copies and reads lie on one queue, and that is the first thing to read.

## Proof

- Tests that marked pieces and the others never share a block, beside the tests of BUILD-027.
- Tests of the stubs for the views and the copy against made up calls.
- `brain gates` green.
- A pass of the usual replay without and with it. Video memory falls by at least 120 MB, the frame rate is the same, and the pictures differ no more than two passes of one build do. People, birds and the tractor's driver are looked at side by side.
- A drive in free roam past spectators, and a race track.
- What only other machines can show is AMD and Intel, TODO-018.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | pending |
| 2 | The queue that reads the skeletons, and the places with their bytes | | agent | pending |
| 3 | The meshes in blocks of their own mark, tests first | | agent | pending |
| 4 | The skeletons, their views and their copy, tests first | | agent | pending |
| 5 | The docs | | agent | pending |
| 6 | The gates green | | agent | pending |
| 7 | The owner's passes and drive | | agent | pending |

