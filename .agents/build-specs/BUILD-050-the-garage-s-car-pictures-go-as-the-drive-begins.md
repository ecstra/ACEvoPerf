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

A player who opens the vehicle picker in a garage of free roam, or the map from the pause menu, drives on with 680 MB of textures for the world in place of some 958, BUG-042. After this the 283 MB go back to the world as the garage, the map or the pause is left. The owner's word is of 2026-12-26 at 17:37, "Merge and start".

## Behaviour

- Once the driving screen has loaded, whichever way it was opened, the mod has the game empty its store of car pictures in the main loop's next frame, with the game's own function for it, where the store has any.
- Before every world loads it does so as today, BUILD-030.
- The picker and the map load the pictures again the next time they open, as after a new world today.
- The log says once for each of the two occasions how many pictures went the first time. The summary says how many went and at how many loads and starts of a drive.

## Edge cases

- A garage visited without the picker. The store is empty and nothing is called.
- The picker opened and no car taken, or a car taken and the picker opened again before the garage is left. The store fills once and goes once, as the garage is left.
- Any other page that loads, the garage's own, the pause menu, the replay or a display of the car. Nothing is done.
- The pause left without the map. The store is empty and nothing is called.
- Leaving free roam from within the garage. The next world's load empties the store as today.
- The page loads on a helper of the game's while the main loop runs. The helper only leaves a note, and the main loop empties the store in its next frame.
- 6 to 24 GB, NVIDIA, AMD, Intel, any resolution and Proton. The pictures have one size everywhere. Nothing here is the card's or Windows'.
- A build of the game whose bytes differ. Both occasions stand down with one line.

## Out of scope

- The 283 MB while the picker is open, which it needs to show its pictures.
- The world's textures that make room as the picker opens. They come back as the store goes.

## Decisions

**Is this the best method?** Yes, by what was read on 2026-12-26.

- **The cause.** The store of `docs/systems/ui-engine.md` is emptied by the game as a session starts and by the mod before a world loads. Neither comes between a garage or the map and the drive.
- **The place that says so.** The menu's engine tells the game of each page that has loaded, `0xE5C5F0`, and the game itself looks there whether the page's address has `/hud.html` in it. The mod stands at the call before that, `0xE5C6BD`, and looks for the same. Every way back to the drive goes through it, as the log's line `Last ui url loaded` shows for the garage, the map and the pause.
- **The place that empties.** That function runs on a helper of the game's, since a job runs the menu's engine, and the game empties the store in its main loop alone. So the mod empties it there too, at the call `0x79E3AA`, which the loop makes in every frame with the object the emptying takes. In all other frames it costs one look at a flag. The recorder of the test build gives up that call.
- **Not at the game's telling of a screen, `0x7D76A0`,** the first way built. The map and the pause open the driving screen without it, see Changes.
- **Not as the picker closes.** The garage shows the car and lets the player open the picker again, and each opening would load 283 MB once more.
- **Not every change of screen.** A page that still shows the pictures would lose them.
- **Not fewer or smaller pictures.** The picker would show empty places.
- **Not leaving the loading out.** A picture asked for by its address, `/thumbnail/<car>/<view>`, is loaded when it is needed, `0xE5DA8D`. But there is a second way, by a key, `0xE5FFB0`, which looks in the store alone and says `Thumbnail texture not found in cache` where it has none, so a page that asks that way would show nothing.
- **Leaving it out for the map alone** would be better still, since the map shows none of them as far as seen. The request is the same as the picker's, so the mod would have to know which page asks. That is not read yet and belongs to BUG-012.
- **The weakest point** is that each opening of the map loads the 283 MB again, and the world gives up as much detail for that time and gets it back after. The time the emptying takes was the other. In the first launch the longest frame as a garage is left was 175 to 231 ms with it and 186 to 190 without, so it does not show.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The places in the exe, the hook at the text and the rule for it, with tests | | agent | done |
| 2 | The log's lines and the summary for both occasions, with tests | | agent | done |
| 3 | The owner's launch, the picker in a garage, then a short drive, the picker again and a second drive | | agent | pending |

## Changes

- **2026-12-26, 18:00, the place.** The owner's launch of 17:44 to 17:51, `logs/garage-1-20261226/`, build `92ebf02`, showed the 283 MB come back at each of three garages, and gone again at 17:46:15 as he opened the map from the pause menu. The map asks for all car models too, `Requesting car models`, and its way back opens the driving screen from the page's own script, which the first place never heard of. The world had 551 MB for the next 80 s, to the next garage. An older session, `logs/ground-snap-1-20261225/` at 12:13:53, has the same. So the mod listens for the page itself now.

## Proof

- Tests of the hook with stand ins for the game's functions, for the driving screen, other screens, long and short texts and an empty store.
- The bytes of every place checked against the exe.
- `brain gates` green.
- The launch's `acevo_streamer.csv`. `kept_out` falls by some 4,450 tiles as each garage is left, and the picker shows all its pictures the second time.
