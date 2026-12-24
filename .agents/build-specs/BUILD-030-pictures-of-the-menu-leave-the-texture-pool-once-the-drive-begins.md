---
name: BUILD-030-pictures-of-the-menu-leave-the-texture-pool-once-the-drive-begins
kind: build-spec
description: the game empties its store of 278 car pictures before a race and forgets it before free roam, so the mod has it do so before every world loads and gives 278 MB back
updated: 2026-12-24
links: [bugs/BUG-022-the-car-selection-page-keeps-280-mb-of-texture-memory-for-the-rest-of-the-session.md, docs/systems/ui-engine.md, docs/systems/directstorage-and-video-memory.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/menu-pictures-go-while-driving
born: 2026-12-24
done: 2026-12-24
---

## Changes

- 2026-12-24, 22:20. The first plan had the menu's engine clear its unused pictures. Its cause was wrong, and it was set back to a draft before any code. The engine never held the car pictures.
- 2026-12-24, 22:41. Written anew from what the session `menu-1-20261224` showed and the exe says, BUG-022.

## Goal

Opening the car selection once costs 278 MB of the texture pool until the game is quit, BUG-022. The game itself empties that store as a practice or a race starts and forgets it for free roam. After this it is emptied before every world loads, and the room goes to the world.

## Behaviour

- As the game begins to load a world, for free roam, a race, a replay or the menu's showroom, the mod has it empty its store of car pictures, with the game's own function for it.
- It happens before the first texture of the new world is asked for.
- The car selection loads its pictures again the next time it opens, as it does after a race today.
- One log line at the first time it emptied some says how many pictures went. The summary at exit says how often it emptied some and how many pictures in all.

## Edge cases

- A store that is empty, as in every launch where nobody opened the car selection. Nothing is called.
- A practice or a race. The game has emptied the store already, so the mod finds nothing and does nothing.
- A picture of the store that a page still shows. The store only lets go of its own hold, and the texture lives until the page lets go too.
- Pictures still loading as the page is left. They are in the store from the start and go with it, as at the start of a race.
- A deleted texture that a shader still names. Its entry reads black since BUILD-023, so the card does not fault.
- 6 to 24 GB, NVIDIA, AMD, Intel and any resolution. The pictures have one size everywhere, and every card has at most 1,433 MB of textures, so the share is the same or larger on a smaller card.
- Proton. No call into Windows is added.
- A game build whose bytes differ, or a menu's object of another kind than the known one. Nothing is done, for the first with one line that says why.
- An update in which the game empties the store itself. The mod finds it empty and does nothing.

## Out of scope

- Loading the car pictures only as one scrolls to them. The page would open faster, and it needs a change to the game's own pages.
- Emptying the store while the menu is open.

## Decisions

- **Is this the best method?** The cause was measured on 2026-12-24 and then found in the exe.
  - The car selection asks for the list of all models, and the answer has the game load a thumbnail for each, `ThumbnailLoadCommandMulti`, sent at `0x169DD86`. They go into a store of the game's own, a map at `+0x580` of the interface object with its count at `+0x588`, filled at `0xE6F260`.
  - The game has a command that empties the store, `ThumbnailClearCache`, handled at `0x7D74C0` and done at `0xE722A0` under the store's own lock. It is sent from two places, the start of a session at `0x16D0CC5` and the answer of a multiplayer server at `0x1719320`.
  - The start of a session writes `Request session start` into the game's log. In all logs kept, every practice and every instant race has that line before it, and no free roam drive does, BUG-022.
- So the fix is the game's own step at the one place it was left out. Nothing is freed in a way the game does not free it itself.
- Emptying it as the car selection closes was weighed. It would give the menu's showroom the room too, and each visit would load 278 MB again.
- Sending the game's command at the start of free roam alone was weighed. It would mirror the game, and a replay after the car selection would still be short.
- Having the store load fewer or smaller pictures was weighed. The page would show empty places or worse pictures.
- The place is the function that starts every load of a world, `0x7DCCF0`. It belongs to the same object as the handler of the command, so the mod needs nothing it would have to look for. The three sessions read for it show its line `Loading started` at each free roam, race, replay and showroom.
- **The weakest point** is that no recording shows the memory come back at the game's own clearing, since no kept session opened the car selection and then started a race. The launch shows it. The other was the thread, and it was read before any code. The object's main loop, `0x79D200`, runs the commands that came in at `0x79E16C` and starts the load at `0x79E355`, so the mod's call comes where the game's own would, on the same thread.

## Proof

- A test of the stub at the load's start, that the game's call still gets its arguments.
- Tests that an empty store is left alone and that the count is read from its place.
- The bytes of every place checked against the exe.
- `brain gates` green.
- A launch by the owner, the same as `menu-1-20261224`. The car selection first, then free roam. The pool stands near 850 tiles as the world begins to load, where it had 5,272, and the car selection shows all its pictures again after the drive.
- What only a player's machine can show is another card. Nothing in it depends on the card.
- Shown on 2026-12-24 in session `menu-2-20261224`, 864 tiles as the world begins to load and all pictures there after the drive. BUG-022 has the numbers. A replay and a race after the car selection were not driven, and both go through the same start of a load.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | done |
| 2 | The places in the game and the engine, with their bytes | | agent | done |
| 3 | When it is due, with its tests | | agent | done |
| 4 | The hook and the log lines | | agent | done |
| 5 | The docs and BUG-022 | | agent | done |
| 6 | The gates green | | agent | done |
| 7 | The owner's launch | | agent | done |

