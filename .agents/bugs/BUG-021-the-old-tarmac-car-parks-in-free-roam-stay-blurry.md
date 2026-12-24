---
name: BUG-021-the-old-tarmac-car-parks-in-free-roam-stay-blurry
kind: bug
description: the ground's old tarmac beside the Ringwerk shows as a smooth blur close to the car, the same with and without the mod's fixes, though its texture is 4,096 texels wide
updated: 2026-12-24
links: [bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md, docs/systems/texture-numbers.md]
author: ecstra
editor: ecstra
status: fixed
severity: bug
area: streaming
reported: 2026-12-24
---

## Problem

In free roam the car park the car drives over after the crash in the forest, just before the Ringwerk, is a smooth brown and grey blur right in front of the car. The road beside it is sharp. The owner sees it there every time, and similar ground in other places. Seen on 0.10.2 in the replay of the owner's drive, from 1:56 to 2:00.

## Evidence

- The owner on 2026-12-24, 13:57 to 14:06, in chat: "There is this one place where blurry texture is still there. The forest itself wasnt blurry anymorer.", "That blurry ground always stays there", "there is grass coming through the blurry ground, so perhaps that ground should have never been there at all?" and "I saw similar blurry gound elsewhere as well". His screenshot is `blurry-ground-at-the-ringwerk.webp` in session `ground-1-20261224`.
- Pictures `0116000.bmp` to `0120000.bmp` of three versions show the same blur, with no fix in `pass-2-no-fixes-20261224`, with every fix in `pass-3-every-fix-20261224` and with the ground in parts in `ground-1-20261224`. The texture memory was 1,024 MB in the first and 1,262 MB in the others, and the last gave other textures 121 MB more. So room alone does not decide it.
- It is the ground itself. The heights file gives the ground there the same distance below the camera as everywhere else on the drive, 2.5 to 2.6 m, so no second piece lies on top.
- The material there is number 16, counted from 0 in `eifel.terrainnew`, named `old_tarmac`. The forest beside it is 7, `forest_softwood`, the meadows are 4, `grass_medium`, and under the roads lies 33, `under_roads`, which all fit what the pictures show.
- `old_tarmac.material` names a colour texture of damaged tarmac, 4,096 by 4,096 texels, and mixes the satellite picture in, near the car too. Cracks and stones of that texture do not show anywhere in the pictures.
- A light patch with a straight edge lies beside it at 2:00, in all three versions. What it is was not looked at.
- 2026-12-24, read from the ground's shaders. The satellite picture is multiplied onto the colour texture and covers none of it, so the tarmac's cracks would show in full. The pictures show detail finer than 8 pixels of 1.1 percent of the brightness there and 5 to 8 percent on the road beside it. The texture has 8 percent with 1,024 texels loaded and 3.6 with 256, its coarsest. So it is loaded at its coarsest or close to it.
- The ground's feedback shader does note the texture and the detail it needs. Its number is small enough for the shaders, no setting caps it, and no other material shares it.
- `docs/systems/texture-streamer.md` has how the streamer ranks, read the same day. Textures the card did not see ask up to their finest level by distance alone, and road surfaces among them rank above most of what is on the screen. So room may go to textures nobody looks at. In the snapshot of a loading screen that was about four fifths of all that was asked for. A drive has to show it.
- **The cause, 2026-12-24, 15:02 to 15:13, session `textures-1-20261224`.** A development build of 658205a wrote every texture and every ask once a second, first over the replay and then in free roam. At 1:56 to 2:02 of the replay the tarmac was loaded at its coarsest, 256 texels, while the card needed the finest. It asked at ranks 24,651 to 25,080, and the last ask granted in those seconds had 24,250 to 24,800, so it came and went at the edge. What was granted, up to 1,024 texels, did not load in those 6 s, since the game promises room that is taken. Both are in `docs/systems/texture-streamer.md`.
- The same recording at the owner's stops, 15:10 beside the hotel's sign and the Ringwerk, and 15:12 beside a fire truck. The truck's textures stayed at their coarsest from 15:12:28 to 15:12:42 though a finer level was granted all the time. The card never reports them, and they had the same rank as everything else within about 50 m.
- 2026-12-24, session `order-2-20261224`, the second launch of BUILD-025, with the owner's pictures. The hotel sign, the wall and the buildings were blurry for some seconds and then sharp. **The strip of grass beside the hotel's drive never got sharp**, `sign-side-grass.webp`. At 16:16:40 and 16:16:46 the card reported about 20 pixels of `grass_2_general_albedo` and said 256 texels of 4,096 are enough, so the rule asked for no more. Either that is another material, or the card's word is too low for this ground.
- The dark edge under the trees in his picture `highway-dark-grass.webp` was held against the replay's pictures at 2:40, 3:00 and 3:20. The forest's edge is as dark there with every fix left out as with this version. His very spot is not in the replay.
- **Fixed by BUILD-025.** At 1:56 to 2:02 of the replay `tarmac_damaged_2_Albedo` was at its coarsest, 256 texels, all through session `textures-1-20261224`, and at its finest, 4,096, in session `order-3-20261224`. The strip of grass by the hotel's drive was not looked at again and goes on in BUG-002.

## Fix

The cause is the order the game serves its textures in. The tarmac under the car ranked behind roads the card did not see, and the game promised room that other textures held, so what was granted last never loaded. BUILD-025 puts what the screen needs first and grants only the room there is, commits 620e76d, 11e53df and cb01c83.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | See which level of the old tarmac's colour texture is loaded while the car stands on it | | agent | done |
| 2 | Where it stays coarse, find how the streamer ranks the textures of the ground's materials | | agent | done |
| 3 | A fix spec for the owner's ack, or a note that the material is made this way | | agent | done |
