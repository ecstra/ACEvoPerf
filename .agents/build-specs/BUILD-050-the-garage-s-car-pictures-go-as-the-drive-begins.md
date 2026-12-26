---
name: BUILD-050-the-garage-s-car-pictures-go-as-the-drive-begins
kind: build-spec
description: the vehicle picker in a garage of free roam leaves 283 MB of car pictures in the texture pool, so the game empties its store of them as it opens the driving screen too, with its own function and in its own main loop
updated: 2026-12-26
links: [bugs/BUG-042-the-vehicle-picker-in-a-free-roam-garage-keeps-283-mb-of-the-texture-pool-until-the-game-is-quit.md, build-specs/BUILD-030-pictures-of-the-menu-leave-the-texture-pool-once-the-drive-begins.md, docs/systems/ui-engine.md]
author: ecstra
editor: ecstra
status: closed
branch: fix/the-garage-s-car-pictures
born: 2026-12-26
done: 2026-12-26
---

## Goal

A player who opens the vehicle picker in a garage of free roam, or the map from the pause menu, drives on with 680 MB of textures for the world in place of some 958, BUG-042. After this the 283 MB go back to the world as the garage, the map or the pause is left. The owner's word is of 2026-12-26 at 17:37, "Merge and start".

## Behaviour

- Once the driving screen has loaded, whichever way it was opened, the mod has the game empty its store of car pictures in the main loop's next frame, with the game's own function for it, where the store has any.
- Before every world loads it does so as today, BUILD-030.
- The picker loads the pictures again the next time it opens, as after a new world today.
- **The map of free roam gets no car pictures.** While the menu shows its page `freeroam-map`, the game's loading of each picture is left out. Any other page gets them as today.
- The log says once for each of the two occasions how many pictures went the first time, and once that the map's were left out. The summary says how many went and at how many loads and starts of a drive, and how many were left out.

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
- **Left out for the map alone.** The menu's own code, `uiresources\js\components.js`, has the map ask for all car models into a list that nothing reads, and its page shows no car picture. The request is the picker's too, so the mod goes by the page. The menu tells the game its page before it shows it, a state copied at `0x881DD7` whose first name is `freeroam-map`, and the game loads the pictures one after the other at `0x7D67A6` in the main loop. A page that has just loaded counts as no map until it says so, so the picker can never go without by a leftover.
- **The weakest point** is that each visit to the picker loads the 283 MB again, which its logos wait behind as they do on the first visit, BUG-043. The time the emptying takes was the other. In the first launch the longest frame as a garage is left was 175 to 231 ms with it and 186 to 190 without, so it does not show.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The places in the exe, the hook at the text and the rule for it, with tests | | agent | done |
| 2 | The log's lines and the summary for both occasions, with tests | | agent | done |
| 3 | The owner's launch, the picker in a garage, then a short drive, the picker again and a second drive | | agent | done |

## Changes

- **2026-12-26, 18:00, the place.** The owner's launch of 17:44 to 17:51, `logs/garage-1-20261226/`, build `92ebf02`, showed the 283 MB come back at each of three garages, and gone again at 17:46:15 as he opened the map from the pause menu. The map asks for all car models too, `Requesting car models`, and its way back opens the driving screen from the page's own script, which the first place never heard of. The world had 551 MB for the next 80 s, to the next garage. An older session, `logs/ground-snap-1-20261225/` at 12:13:53, has the same. So the mod listens for the page itself now.
- **2026-12-26, 18:16, the map.** The launch of 18:04 to 18:08, `logs/garage-2-20261226/`, build `16a8fc4`, had the pictures go after all five visits, three of the map and two of a garage, 1,397 in all. But each opening of the map had to wait for them, 2.7, 2.7 and 2.4 s, where only the first did before, and the owner saw it, "it takes way longer to load the map on each run now, but it does load fully it seems like". So the map gets none any more.

## Proof

- Tests of the hook with stand ins for the game's functions, for the driving screen, other screens, long and short texts and an empty store.
- The bytes of every place checked against the exe.
- `brain gates` green.
- The launch's `acevo_streamer.csv`. `kept_out` falls by some 4,450 tiles as each garage is left, and the picker shows all its pictures the second time.
- **Proven in the owner's launch of 2026-12-26, 18:19 to 18:21**, `logs/garage-3-20261226/`, build `d32f30c`, no crash. The map was opened twice and had its pieces within 0.3 s, 558 car pictures were left out, and the room for the world's textures did not move. The garage took 279 MB and gave them back as it was left, with the car pictures loaded again for it after the main menu's were let go of. The longest frame on the way back is 153 to 169 ms, as in drives before this change, BUG-046. The owner wrote "Map is instant now" and named no missing picture in the picker.
