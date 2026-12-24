---
name: BUILD-031-people-and-other-models-that-bend-share-their-memory
kind: build-spec
description: people, birds and drivers take 458 MB in free roam where 300 would do, since each of their 4,100 small buffers takes a slot of 64 KB, a skeleton of five bones too
updated: 2026-12-24
links: [build-specs/BUILD-027-small-model-pieces-share-their-memory.md, docs/systems/directstorage-and-video-memory.md, todos/TODO-023-find-out-whether-the-texture-pool-can-be-made-of-many-blocks-that-make-room-and-take-it-back.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/people-share-their-memory
born: 2026-12-24
done: 2026-12-24
---

## Goal

Models that bend, people, birds and the drivers of tractors, were left out of BUILD-027, since their buffers carry the mark that the card may write to them. In free roam 4,046 of them take 388 MB and hold 208 MB. After this they share memory as the others do, and about 160 MB come back in free roam, about 20 on a race track.

It makes nothing sharper by itself. While driving the card had 845 MB or more to spare in the four sessions of 2026-12-24, and the models were never held back. The textures are what is short, and their pool has a fixed size. So the room counts once the pool can use it, TODO-023, and before that for a graphics change, a larger picture and other programs.

## Behaviour

- **The meshes.** A vertex, skinning or shadow buffer of a model that bends, up to 256 KB, gets a place in a block of 4 MB as in BUILD-027. The blocks of these carry the same mark their pieces had, and no other piece lies in them.
- **The skeletons.** Each bending model on the map keeps two buffers of 16,384 bytes, room for 256 bones, for this frame and the last. Each gets a place in such a block too, where it takes a slot of 64 KB today.
- The making of a skeleton, `0x1E942CE`, gives a place in a block. The game reads, writes and fills a skeleton through three functions of its own, the view for reading `0x207A360`, the one for writing `0x207B3A0` and the copy `0x2078260`, and the mod adds the place inside the block in each.
- One log line says that the skeletons share, or why not. The summary of BUILD-027 counts these pieces too.

## Edge cases

- Two skeletons of one block copied in one frame. The game sets the state of the buffer before each copy and back after it, one after the other in one list, so the block goes through the same states one copy at a time. All 75 of the captured frame lie in one list.
- A skeleton read on the card's second queue while another of its block is copied. It does not happen. Everything of a frame runs on one queue, and the second one only gets the changes of state around DirectStorage's loads, which leave skeletons out, `0x21AEF86`.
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
- **The weakest point** is the skeletons' state, which now belongs to a whole block. It holds as long as all copies and reads lie on one queue. That was read first, from the queues a session of 2026-12-24 recorded and the code that hands lists to the second one.
- The meshes' loads change the state of a buffer too, on the second queue and for each piece, BUILD-027's among them. So a block may be named more than once in one change. Direct3D's own rules frown on that, and they do on the game's change as it stands, since a buffer is back in the common state by then. A buffer has no layout, so to the card each is only a wait. The launches of BUILD-027 ran with it.

## Proof

- Tests that marked pieces and the others never share a block, beside the tests of BUILD-027.
- Tests of the stubs for the views and the copy against made up calls.
- `brain gates` green.
- A pass of the usual replay without and with it. Video memory falls by at least 120 MB, the frame rate is the same, and the pictures differ no more than two passes of one build do. People, birds and the tractor's driver are looked at side by side.
- A drive in free roam past spectators, and a race track.
- What only other machines can show is AMD and Intel, TODO-018.

## Changes

- 2026-12-24, 23:21 to 23:43, the launch, `logs/people-1-20261224/`. A whole pass of the replay, some three minutes of free roam past spectators and a race at the Red Bull Ring. No crash, and the owner's word was "People were fine as much as my eyes could tell". Before is `logs/car-1-20261224/`.

| Measured | Before | Now |
|---|---|---|
| Video memory, replay for the speed | 4,091 MB, 4,167 at most | 3,908 MB, 3,968 at most |
| Video memory, replay for the pictures | 4,103 MB | 3,919 MB |
| Video memory, free roam, over different roads | 4,172 MB | 3,968 MB |
| Texture pool the game picked | 1,264 MB | 1,224 MB |
| Pieces that share, at the best moment | 7,297 in 54 blocks | 10,877 in 81 blocks |
| Less than a buffer for each | 338 MB | 486 MB |
| Frame rate, replay | 71.9 | 71.8 |
| Slowest frame of 100 on average, replay | 47.3 | 47.9 |

- 40 MB of the difference are the smaller texture pool, so about 140 come from this.
- Of 153 places 5 were 0.3 to 0.5 ms slower and none faster, where one place differs by up to 0.3 ms by itself.
- The pictures differ in 3 of 153, at 1:50 to 1:54, which show the dust of the crash in the forest and swaying leaves. The people at the Ringwerk and on its bridge were looked at side by side and are whole. The pictures with birds and the tractor differ no more than two passes of one build do.
- The owner saw people on the bridge near the Ringwerk stand still until he came closer and then jump into place. Three passes from before this change show the same, so it is the game's own, BUG-030.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | done |
| 2 | The queue that reads the skeletons, and the places with their bytes | | agent | done |
| 3 | The meshes in blocks of their own mark, tests first | | agent | done |
| 4 | The skeletons, their views and their copy, tests first | | agent | done |
| 5 | The docs | | agent | done |
| 6 | The gates green | | agent | done |
| 7 | The owner's passes and drive | | agent | done |

