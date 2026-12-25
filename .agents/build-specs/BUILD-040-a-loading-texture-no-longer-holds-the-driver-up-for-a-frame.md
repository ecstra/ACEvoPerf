---
name: BUILD-040-a-loading-texture-no-longer-holds-the-driver-up-for-a-frame
kind: build-spec
description: the game's loading threads hand a texture's tiles to the graphics driver a small part at a time, so the frame gets its turn in between, and test builds write down how long each takes
updated: 2026-12-25
links: [bugs/BUG-034-the-picture-halts-for-a-moment-while-driving.md, docs/systems/texture-streamer.md, docs/systems/directstorage-and-video-memory.md]
author: ecstra
editor: ecstra
status: closed
branch: fix/things-that-jump-out-of-place
born: 2026-12-25
done: 2026-12-25
---

## Goal

While driving in free roam a frame waits for up to 50 ms, two or three times a minute, since a loading thread holds the driver's lock as it places the tiles of a texture. After this the frame waits for no more than one small part of it.

## Behaviour

- The mod stands at the call with which a loading thread places the tiles of one texture, and hands the same tiles to the game's own function in parts, in their order.
- The first part has 2 tiles. One that took under a quarter of a millisecond makes the next twice as large, one over half a millisecond half as large, between 1 and 1,024.
- Each part names the whole region of the texture and tells the driver to leave all tiles but its own as they are. So a call can be cut anywhere, also where one region has hundreds of tiles from all over the pool, as the ground's.
- Where four single tiles in a row take over 3 ms each, small parts do not help on this driver. The rest of that texture goes in one call as today.
- The game's function signals nothing by itself. It is only after all textures of a load are placed that the game has the card say so, and that stays as it is.
- The summary says how many textures were placed in how many parts, the longest part and how often the rest went at once.
- **In development builds** `acevo_placings.csv` has a row for each texture placed, with its tiles, its parts, how long it took and the longest part.

## Edge cases

- A texture of 2 tiles or fewer. One call as today.
- A stretch of several tiles in a row. It stays whole.
- Lists that do not have as many tiles as each other. One call as today.
- A list that does not read, is empty or longer than 65,536. One call as today.
- Several loading threads at once. Each has its own count of parts, and they share totals alone.
- The world that loads behind the loading screen places thousands. A call more costs some 30 microseconds, so a load of 3,000 textures in three parts each takes 0.2 s more spread over the game's 12 loading threads.
- The pool is full or a load is cancelled between two parts. The game looks at neither while it is in this call, so nothing changes.
- **NVIDIA, AMD and Intel, 6 to 24 GB, any resolution.** The size of a part goes by what the driver of the machine takes for it, not by a number from this laptop. Where a driver places a whole texture at once in no time, nearly all go in two or three calls.
- A game build whose bytes differ. It stands down with one line.

## Out of scope

- The other two calls that place tiles, the frame's own and one of the ground's, `0x1EB133C`. No look found either holding the lock for long.
- The time itself. A tile that changes from one kind of texture to another still costs the loading thread as much, see Changes. It only no longer costs the frame.

## Decisions

- **Is this the best method?** The cause is measured in the game and made to happen outside of it, see Changes. Tiles change between the ground's kind of texture and all others', and each change costs the driver. Two ways would take the change away. A memory of its own for the ground is some 125 MB beside the pool, going by the 100 squares a load brings in, which 6 GB cards do not have to spare. And the heights as `R16G16_UINT`, which the driver does not slow down for, cannot be read by the game's shader, which wants one number of 32 bits. So the change stays, and the frame no longer waits for more than one of them.
- Setting the ground's own tiles aside as it drops them, so that the next ground takes those, was weighed as well. It would save the loading threads some 0.3 s a minute and needs the mod in the pool's own handing out, where the hang of BUG-001 lies. It stays a possibility.
- Letting the frame go first by a flag was weighed. It needs the mod at each of the frame's calls into the driver, of which at least three wait for this lock. Measured outside of the game, a thread that wants the lock gets it within half a millisecond while another places 200 textures without a pause, so the driver hands it on by itself.
- Neighbouring tiles as one stretch of memory were weighed. The driver takes a tenth of the time for those, but the pool hands out tiles one at a time from all over it.
- Placing on the frame's own thread in small parts was weighed. It moves the work to where it hurts.
- **The weakest point** is whether the driver takes a call with skipped tiles for what it is. Checked on the owner's card and on Windows' software one. 119 tiles of the ground's levels, placed in parts of 1 to 5, hold exactly what they hold placed at once, written through themselves and through another texture on the same tiles. On AMD and Intel it is Direct3D's own rule and not tried.

## Proof

- Tests first. The rule for the next part over made up times, one that gets faster, one that never does, and the cuts of made up lists. The hook over made up lists and a stand in for the game's function, whose parts put together are the list as it was.
- `brain gates` green.
- One launch by the owner with the development build. In `acevo_placings.csv` no part of the ground's 14, 25 and 81 tiles takes over 5 ms once the first one is behind, and `logs/tools/placings.py` shows the longest.

## Changes

- 2026-12-25, 15:54 and 15:56, the owner's ack, "Build it" and "We can proceed with this. Continue with the build".
- **The first launch, 16:18 to 16:22**, `logs/parts-1-20261225`, development build 5c8a9e2. The first draft cut a call only between two regions of a texture, and began with 32 tiles. The slow calls were not cut at all. But the rows say what they are. Of 20,171 textures the slow ones have 14, 25 and 81 tiles, 7 to 123 ms each, and all others take a tenth of a millisecond. Those are the levels of the ground's heights, 34 blocks wide at the finest. As the world loads they take 0.3 to 2 ms, and from the first minute of driving on 10 to 75. 14 of the drive's 20 long frames had one under way.
- **Why the ground is slow.** Made to happen outside of the game on the owner's card. A tile that held a BC7 texture and now gets an `R32_UINT` one costs 0.12 ms, 20 times the usual. So do `R8G8B8A8` and `R32_FLOAT`, while `R16_UINT`, `R16G16_UINT`, `R32G32_UINT` and BC7 on BC7 cost nothing more. A new texture, places in order, clearing the tiles first or allowing simultaneous access change nothing. With nothing else on the pool in between it is quick. So the driver keeps the two kinds of memory apart, and the game's one pool for all mixes them.
- With parts of 4 tiles that skip the rest, a frame outside of the game waited 2 to 3.6 ms at most where it waited 12 to 19, and the placing took a third longer.
- The game ended as the owner paused at the end of that launch. It was the development build's look at the game's threads, TODO-026, and none of the fixes.
- The owner gave his word at 16:31 to change the tests of the first draft, "Yes, update them (Recommended)".
- **The second launch, 16:46 to 16:49**, `logs/ground-parts-1-20261225`, development build b0b3a92. The ground's 14, 25 and 81 tiles still take the loading thread 7 to 138 ms, and the driver gets them in pieces of 5.5 ms for the first and 4.2 at most after it, 1 to 2 as a rule. 18,294 textures went in 32,985 parts, and none was given up on. In all 159 readings the finest ground was drawn within 96 m, and a road was short of its detail in 1 of 34,119. The game paused and quit as it should.
- **One long frame is left of it**, 43 ms at 16:47:50, as ten squares of ground were placed one behind the other. A frame makes several calls into the driver and waits for a piece at each. Tried outside of the game, a frame with twelve such calls waits 61 to 77 ms with the ground placed at once, 10 in parts, and 5 where the loading thread rests after each slow part for as long as it took. That makes the placing 2.5 times as long. It is left for the stable 80, BUG-034, as the owner agreed for the smaller stutters.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | done |
| 2 | The parts and their rule, tests first | | agent | done |
| 3 | The rows of the development build | | agent | done |
| 4 | The docs and the gates green | | agent | done |
| 5 | The owner's drive | | agent | done |

