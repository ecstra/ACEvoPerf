---
name: BUILD-040-a-loading-texture-no-longer-holds-the-driver-up-for-a-frame
kind: build-spec
description: the game's loading threads hand a texture's tiles to the graphics driver a small part at a time, so the frame gets its turn in between, and test builds write down how long each takes
updated: 2026-12-25
links: [bugs/BUG-034-the-picture-halts-for-a-moment-while-driving.md, docs/systems/texture-streamer.md, docs/systems/directstorage-and-video-memory.md]
author: ecstra
editor: ecstra
status: acked
branch: fix/things-that-jump-out-of-place
born: 2026-12-25
---

## Goal

While driving in free roam a frame waits for up to 50 ms, two or three times a minute, since a loading thread holds the driver's lock as it places the tiles of a texture. After this the frame waits for no more than one small part of it.

## Behaviour

- The mod stands at the call with which a loading thread places the tiles of one texture, and hands the same tiles to the game's own function in parts, in their order.
- The first part has 32 tiles. One that took under a quarter of a millisecond makes the next twice as large, one over half a millisecond half as large, between 16 and 1,024.
- Where two parts of 16 tiles in a row take over 3 ms each, small parts do not help on this driver. The rest of that texture goes in one call as today.
- The game's function signals nothing by itself. It is only after all textures of a load are placed that the game has the card say so, and that stays as it is.
- The summary says how many textures were placed in how many parts, the longest part and how often the rest went at once.
- **In development builds** `acevo_placings.csv` has a row for each texture placed, with its tiles, its parts, how long it took and the longest part.

## Edge cases

- A texture of 32 tiles or fewer. One call as today.
- A list of tiles that cannot be cut, where one region of the texture has several stretches of memory or the other way round. It is cut only where both lists end at the same tile, and goes whole where they never do.
- A list that does not read, is empty or longer than 65,536. One call as today.
- Several loading threads at once. Each has its own count of parts, and they share totals alone.
- The world that loads behind the loading screen places thousands. A call more costs some 30 microseconds, so a load of 3,000 textures in two parts each takes 0.1 s more spread over the game's 12 loading threads.
- The pool is full or a load is cancelled between two parts. The game looks at neither while it is in this call, so nothing changes.
- **NVIDIA, AMD and Intel, 6 to 24 GB, any resolution.** The size of a part goes by what the driver of the machine takes for it, not by a number from this laptop. Where a driver places a whole texture at once in no time, nearly all go in two or three calls.
- A game build whose bytes differ. It stands down with one line.

## Out of scope

- The other two calls that place tiles, the frame's own and one of the ground's, `0x1EB133C`. No look found either holding the lock for long.
- Why one call takes so long in the game. Measured outside of it on the owner's card, 1,024 scattered tiles take 2 to 4 ms, and none of these made it 40, the kind of queue, a pool in full use, 6,000 textures alive, tiles used again without clearing them, or 200 textures on end. The rows say what it is in the game.

## Decisions

- **Is this the best method?** What is known is who holds the lock, in which call and for how long, from the rows of `logs/cleaned-1-20261225`. In every look at a block the same thread was inside one and the same function of the driver. What is not known is what makes that call slow. So the parts go by the clock, which is right whether the time is in the tiles or not, and give up where they do not help.
- Letting the frame go first by a flag was weighed. It needs the mod at each of the frame's calls into the driver, of which at least three wait for this lock. Measured outside of the game, a thread that wants the lock gets it within half a millisecond while another places 200 textures without a pause, so the driver hands it on by itself.
- Neighbouring tiles as one stretch of memory were weighed. The driver takes a tenth of the time for those, but the pool hands out tiles one at a time from all over it.
- Placing on the frame's own thread in small parts was weighed. It moves the work to where it hurts.
- **The weakest point** is that a slow call may be slow for its first tile already. Then the parts give up after two, and the block is one part longer than today. The rows show it, and the fix is another one then.

## Proof

- Tests first. The rule for the next part over made up times, one that gets faster, one that never does, and the cuts of made up lists. The hook over made up lists and a stand in for the game's function, whose parts put together are the list as it was.
- `brain gates` green.
- One launch by the owner with the development build. No frame waits over 5 ms for a loading thread, by `logs/tools/stall_who.py`, or the rows name what a slow call has in common.

## Changes

- 2026-12-25, 15:54 and 15:56, the owner's ack, "Build it" and "We can proceed with this. Continue with the build".

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | done |
| 2 | The parts and their rule, tests first | | agent | pending |
| 3 | The rows of the development build | | agent | pending |
| 4 | The docs and the gates green | | agent | pending |
| 5 | The owner's drive | | agent | pending |

