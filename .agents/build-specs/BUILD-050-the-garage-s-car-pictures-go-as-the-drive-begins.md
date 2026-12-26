---
name: BUILD-050-the-garage-s-car-pictures-go-as-the-drive-begins
kind: build-spec
description: the vehicle picker in a garage of free roam leaves 283 MB of car pictures in the texture pool, so the game empties its store of them as it opens the driving screen too, with its own function and in its own main loop
updated: 2026-12-26
links: [bugs/BUG-042-the-vehicle-picker-in-a-free-roam-garage-keeps-283-mb-of-the-texture-pool-until-the-game-is-quit.md, build-specs/BUILD-030-pictures-of-the-menu-leave-the-texture-pool-once-the-drive-begins.md, docs/systems/ui-engine.md]
author: ecstra
editor: ecstra
status: draft
branch: fix/the-garage-s-car-pictures
born: 2026-12-26
---

## Goal

A player who opens the vehicle picker in a garage of free roam drives on with 680 MB of textures for the world in place of some 958, BUG-042. After this the 283 MB go back to the world as the garage is left. The owner's word is of 2026-12-26 at 17:37, "Merge and start".

## Behaviour

- As the game has its menu open the driving screen, the mod has it empty its store of car pictures, with the game's own function for it, where the store has any.
- Before every world loads it does so as today, BUILD-030.
- The picker loads its pictures again the next time it opens, as it does after a new world today.
- The log says once for each of the two occasions how many pictures went the first time. The summary says how many went and at how many loads and starts of a drive.

## Edge cases

- A garage visited without the picker. The store is empty and nothing is called.
- The picker opened and no car taken, or a car taken and the picker opened again before the garage is left. The store fills once and goes once, as the garage is left.
- Any other screen the game opens, the garage's own, the loading screen, the replay or the pit lane. Nothing is done.
- Leaving free roam from within the garage. The next world's load empties the store as today.
- The game holds back a screen since another has the right of way. The text of it is never made at the place the mod stands at, so nothing is done.
- 6 to 24 GB, NVIDIA, AMD, Intel, any resolution and Proton. The pictures have one size everywhere. Nothing here is the card's or Windows'.
- A build of the game whose bytes differ. Both occasions stand down with one line.

## Out of scope

- The 283 MB while the picker is open, which it needs to show its pictures.
- The world's textures that make room as the picker opens. They come back as the store goes.

## Decisions

**Is this the best method?** Yes, by what was read on 2026-12-26.

- **The cause.** The store of `docs/systems/ui-engine.md` is emptied by the game as a session starts and by the mod before a world loads. Neither comes between the garage and the drive.
- **The place.** The game hands each change of screen to `0x7D76A0`, a function of the same object as the emptying's handler `0x7D74C0`, both registered side by side at `0x7E3621` and `0x7E3AF3`. The load of a world, `0x7DCCF0`, calls it with that same object at `0x7DD2C8`, so it is the same thread. In the log of the owner's try the driving screen is asked for at 17:29:40.004 and 17:30:20.259, both times right as the garage is left.
- **By the text.** The function makes the screen's text for the game's log at `0x7D7935`. The mod reads that text there, so it needs no place in the message itself, and what it looks for is what every log shows.
- **Not as the picker closes.** The garage shows the car and lets the player open the picker again, and each opening would load 283 MB once more.
- **Not every change of screen.** A page that still shows the pictures would lose them.
- **Not fewer or smaller pictures.** The picker would show empty places.
- **The weakest point** is the time the emptying takes, since it now falls into the change to the driving screen and not into a load. The owner's launch shows it, and that change stands still for 190 ms today anyway.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The places in the exe, the hook at the text and the rule for it, with tests | | agent | done |
| 2 | The log's lines and the summary for both occasions, with tests | | agent | done |
| 3 | The owner's launch, the picker in a garage, then a short drive, the picker again and a second drive | | agent | pending |

## Proof

- Tests of the hook with stand ins for the game's functions, for the driving screen, other screens, long and short texts and an empty store.
- The bytes of every place checked against the exe.
- `brain gates` green.
- The launch's `acevo_streamer.csv`. `kept_out` falls by some 4,450 tiles as each garage is left, and the picker shows all its pictures the second time.
