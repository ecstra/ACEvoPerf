---
name: BUILD-021-load-only-the-ground-near-the-car-so-the-texture-pool-has-room-for-sharp-textures
kind: build-spec
description: the two finest levels of the free roam ground come in by blocks of 64 KB around the car, about 8 MB in place of 127, and the pool gets the rest back for other textures
updated: 2026-12-24
links: [bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md, docs/systems/the-free-roam-ground.md, plans/rust-rewrite-for-0-10.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/load-the-ground-in-parts
born: 2026-12-23
done: 2026-12-24
---

## Goal

The game loads the finest detail of the ground for whole squares of 2 km, though it draws that detail only within about 160 m of the car. After this the ground looks the same and takes about 8 MB in place of 127 on average, and up to 361 where four squares meet. The other textures get that room, 119 MB on average, which is about 13 percent more than the 885 MB they share today.

## Behaviour

- The game keeps loading the coarser levels of each square whole, up to 120 tiles, 7.5 MB. The two finest levels, 1,156 and 289 tiles, are no longer loaded by the game.
- The mod loads those two by blocks of 128 by 128 texels, 64 KB each, only the ones the ground pieces around the car read. It reads them from the game's own package on a thread of its own.
- The blocks live in memory of the mod's own, 200 of them, 12.5 MB, outside the texture pool. The most a place can need is 164.
- Each frame the game asks for every piece of ground whether its detail is loaded. The mod answers for the two finest levels, yes only once every block the piece reads is in place on the graphics card. Until then the game draws the next coarser piece there, as it does today while a square loads.
- **The game draws the coarser piece only where none of its four finer ones is drawn.** So the mod gives the same answer for all four, and answers yes for the finest level only where the level above is there as well. Anything else would leave a hole.
- A block nobody asked for in the last frames gives its place to one that is asked for, the one unused the longest first.
- The mod maps and fills blocks on the queue the game draws with, between two of its frames. So no frame reads a block that is half filled or already given away.
- One log line says the ground loads in parts, or why not. The summary at exit gives the blocks loaded, the most in use at once and the longest a block took.

## Edge cases

- The car drives at 300 km/h. About 18 new blocks a second come in, a little over 1 MB, at a distance of 160 m.
- A car reset, or the start of free roam. Every block is new at once, about 100 to 160 of them. The ground there is one level coarser until they are in, which should take a few tenths of a second.
- A corner where four squares meet. The blocks of all four are asked for, 164 at the most.
- More blocks asked for than there are places. The ones asked for first keep theirs, the rest of the ground stays one level coarser, and one log line says so.
- A block cannot be read or the graphics card refuses a step. After three failures in a row the mod steps aside, the game loads whole levels again as today, and one log line says so.
- The game destroys a square while the mod still holds blocks of it. The mod keeps the texture alive until it has let go of them.
- A graphics change, a new renderer or another track. Every block is dropped and nothing of the old renderer is kept.
- A track with no such ground. Nothing is asked, no memory is taken and nothing changes.
- The game's setting for coarser ground. The game does not ask for the finest level then, so nothing of it is loaded.
- A game build whose places or bytes differ. Nothing is changed, with one line.
- Proton and AMD cards. The same code runs there. It uses only what the game already uses, on one queue.
- A card with 8 to 24 GB. The blocks take the same 12.5 MB, and the pool gets the same room back, which matters less where the game made it larger.
- Another resolution. The pieces around the car and their levels do not depend on it, so the blocks are the same at 1080p and at 4K.

## Out of scope

- A bigger texture pool from the 683 MB of the budget that lie unused. It is the next piece and adds to this one.
- The 460 MB lost to small mesh buffers.
- The ground's pictures, the satview files, which are smaller and stay as they are.
- What the texture streamer ranks first, and the pops of BUG-008.

## Decisions

- **Is this the best method?** The cause, read from the 0.10.2 exe, is that the game's smallest unit to load is a whole level of a square. In the captured frame the parked car needed 49 of the 1,156 blocks of the finest level. Loading by block takes the waste away at its source, and also the 72 MB loads that ran the pool over in BUILD-020.
- The game helps. It asks for each piece of ground whether its level is loaded, and draws a coarser one where it is not. So a late block shows as a little less detail, never as a hole. Only the ground's own two vertex shaders read these textures, always through a view of every level, so no shader changes.
- A bigger texture pool was weighed. It is one number, but on 2026-12-13 a pool that took the card to 93 to 95 percent of its budget cost 8.5 ms a frame. What fits safely below that is about 100 MB. It comes next, with a measurement of its own.
- Leaving the finest level out was weighed. It frees almost as much and makes the ground beside the car half as detailed. That is a loss the player sees.
- Letting the game load the whole level and giving back what is not needed was weighed. The 72 MB would still come in at every border, and the pool would still run over.
- Pointing all blocks that are not needed at one spare block, so the game's own loader does the work, was weighed. It reads all 72 MB from the disk for each move of the car, and the game would free the same block a thousand times.
- Smaller heights, 16 bits or compressed, were weighed. Each needs new shaders in every pass that draws the ground and new data for 230 squares, for a half or a quarter of the size where this takes a fifteenth.
- **The weakest point** is filling blocks into a texture the card is reading. A test program kept reading 164 blocks of such a texture and checking every texel while it swapped 8 at a time. Mapping and filling on the drawing queue gave no wrong texel on the RTX 3060 and none on the AMD graphics chip, and frames were no slower. Mapping on a separate copy queue gave wrong texels on the AMD chip in both runs, so that way is out. A mistake planted on purpose was caught. The program is kept in `logs/probes/tiles.cpp`, outside git.
- The second weakest is the rule of four. It is a rule of the code and gets a test over thousands of car places, that no spot of ground is left without a piece and none is drawn twice.
- **The drawing queue in a player build**, settled on 2026-12-24 from the 0.10.2 exe. The game ends a frame at `0x1F1CDBB`, with the renderer in hand and every list of the frame on its way to the card, and the renderer leads to the queue. The testbench has taken 765 pictures at that very spot in five passes without a fault. Nothing about it needs a development build, so the mapping and filling go there, between two frames and in their order.
- **The asking** is the call at `0xC9FB93`, with the square's heights texture in `rcx`, the piece's level in `r14d` and its place in `r15d` and `[rbp-70h]`, counted in pieces of that level. The mod answers there with the level it holds for this one piece. The card's own texture is `+0x10` of what the game's texture holds at `+0x60`, the way the game's own mapping call takes it.
- **Where it lives.** It is part of `acevo-ground`, which already reads the ground's files, with a name of its own to leave out, `ground-detail`. `acevo-ground-room` stays as it is for whatever the game still loads by itself, and is what holds the pool where the mod steps aside.
- The game carries a covered spot on from level to level, `0xCA0910`, so a spot is drawn once as long as the four pieces of a coarser one answer alike.

## Proof

- Tests of the rules, the blocks a piece reads with its margin of one texel before and two after, the same answer for all four, the finest level only over the next one, the places given away, too many asked for, and the step aside.
- A test over thousands of car places that every spot of ground is covered exactly once, with blocks missing at random.
- The mod's blocks held against the game's package, and a test on the real graphics card that swaps blocks while they are read, run by hand.
- `brain gates` green.
- The owner's drive over many roads, with a car reset and a second visit. In `acevo_streamer.csv` the memory outside the streamer's care stays level where it now jumps by 72 MB, and falls from 335 MB on average to about 215. The log shows no block that failed.
- By eye, the ground beside the car as detailed as before, and no hole.

## Changes

- 2026-12-24, one more reason, from the owner's drive in session `entries-3-drive-20261224`. A square of the ground asked for its finest level, 72 MB, while the pool had 69 MB free, and it stayed at the coarser one for 34 s. The square's wait is what BUILD-020 has it do, and the streamer keeps the pool about that full. With only the blocks near the car to load there is nothing to wait for.
- 2026-12-24, blocks that give their place away are not unmapped. The game does not unmap what it drops either, nobody reads there, and an unmapping could reach the card after a mapping of the game's own.
- 2026-12-24, stepping aside waits until the card is done with the mod's last blocks before the game may load whole levels, so nothing of the mod's lands in the game's blocks.
- 2026-12-24, the line on too many blocks comes after a second in which some found no place, since a car reset asks for new ones a few frames before the old ones may go.
- 2026-12-24, the filling was tried on the RTX 3060 and the AMD graphics chip with the mod's own code, `cargo test -p acevo-hook -- --ignored blocks_land_on_every_real_card`. An Intel card is what only a player's machine can show.
- 2026-12-24, the first launch with it, session `ground-1-20261224`, commit 0b47d39, one whole pass of the replay and no crash. 6,165 blocks came in, none failed, the slowest took 274 ms, and the ground never waited for room. The memory outside the streamer's care fell from 317 MB on average to 195, and none of the 16 jumps of about 72 MB is left. Frames a second are the same, 71.1 against 70.8 and 69.0, and so is the 1 percent low, 46.9 against 47.6 and 42.2.
- All 153 pictures were looked at, small, with no hole, no step and no wrong patch in the ground. The tool named 7 as changed, 5 with the dust of the crash and 1 each with the replay's bar and with moving leaves.
- The jump back to the start between the two runs of the pass worked, which is what a car reset does to the ground. A free drive with a car reset was still missing, since the log of that launch goes from the replay to the menu and ends 30 s later.
- 2026-12-24, 14:17 to 14:21, that drive in free roam with traffic, session `ground-2-drive-20261224`, and one car reset at 14:19:52. 1,626 blocks came in, none failed, the slowest took 183 ms, no load gave up and nothing waited for room. No jump of the memory outside the streamer's care above 40 MB. The owner named nothing wrong with the ground.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The game's drawing queue in a player build, and the place where it asks for each piece | | agent | done |
| 2 | The tests of the rules and of the cover | | agent | done |
| 3 | The rules, which blocks are needed and what each piece is answered | | agent | done |
| 4 | The blocks on the graphics card, their memory, mapping and filling | | agent | done |
| 5 | The reading thread, the step aside and the log lines | | agent | done |
| 6 | The docs, BUG-002 and the ground's doc | | agent | done |
| 7 | The gates green | | agent | done |
| 8 | The owner's drive | | agent | done |

