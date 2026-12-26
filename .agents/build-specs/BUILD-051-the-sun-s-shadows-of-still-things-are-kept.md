---
name: BUILD-051-the-sun-s-shadows-of-still-things-are-kept
kind: build-spec
description: the game draws the shadows of roads, houses and plants anew in every frame, 1.0 to 1.3 ms of the card, so the mod keeps them for three to six frames and draws only what moves in each, which the lab gave back bit for bit
updated: 2026-12-26
links: [plans/free-roam-at-80-fps.md, todos/TODO-036-keep-the-sun-s-shadows-of-things-that-stand-still.md, docs/systems/how-the-sun-s-shadows-are-drawn.md, docs/research/what-is-left-after-the-hidden-triangles.md]
author: ecstra
editor: ecstra
status: dropped
branch: feat/still-shadows-are-kept
born: 2026-12-26
done: 2026-12-26
---

## Goal

The card is the limit of a drive, some 14 ms a frame where 80 fps allow 12.5. In every frame the game draws three pictures of the sun's shadows, 1.28 ms in the forest and 1.00 in traffic at the lab's clock, and 97 of 100 triangles in them stand still. Kept for a few frames they should save 0.4 to 0.6 ms of a drive's frame, 2 to 3 fps, with no shadow that looks different.

## Behaviour

**Still shadows are kept**, crate `acevo-still-shadows`, in every build.

- The mod has a picture of its own beside each of the game's three. What stands still is drawn into the mod's, what moves into the game's, and at the end of each picture's pass the two are put together, the nearer to the sun winning.
- What stands still is what the game has the card count and draw. Traffic cars, walkers and all else the game draws one by one goes into every picture in every frame.
- The near picture is drawn anew every third frame, the middle and the far one every sixth, and never two in one frame while they take turns.
- A picture that is drawn anew holds all things in its box, also those the game leaves out as the camera cannot see their shadow yet. It is laid 4 percent wider than the game's, and still serves only as far as the game's.
- Before a kept picture is used, the mod asks the game's own function where the picture would lie now. Where that box is no longer inside the kept one, the picture is drawn anew in this frame.
- All that need it are drawn in the same frame after a jump of the camera, a change of the time of day by more than a twentieth of a degree of the sun, a change of the quality or the number of pictures, or a frame without shadows.
- The log says once that shadows are kept, with their number and size, and once why not. The summary says how many pictures were drawn anew, by turn, by the camera and for other reasons, and in how many frames the game had its own way.

**Keys of a test build.** Ctrl+Shift+F6 has this fix take turns of 4 s, and Ctrl+Shift+F5 takes the pairs of pictures in a replay.

## Edge cases

- A pass recorded by several threads in parts. The first draw's part clears the mod's picture, and every part that drew into it puts it together at its end, which gives the same picture in any order.
- A part whose list goes on with other passes. The mod leaves that picture to the game, since it would leave its own settings in the list.
- Lists of a frame that never reach the card. The pictures drawn in it do not count as kept.
- Every quality of the shadows in the game's menu has pictures of 512 to 2,048 texels a side, one to four of them, and all are kept. At 4,096 putting one back costs half a millisecond, more than it saves, so there the game would have its own way, with one line in the log.
- The mod's pictures take 6 MB at the owner's quality and 32 MB at the highest. Where the card has no room for them the game has its own way, with one line.
- A headset, which nobody here can test. The game has its own way, with one line.
- MSAA and any resolution. The pictures do not know either, so nothing changes.
- The game's stable options for the shadows. The mod uses whatever place the game's function gives, so they work the same.
- Plants in the wind and the crowd. Their shadows move 20 times a second near the camera and 10 times farther off at 60 fps, and the detail there is 0.4 m and coarser.
- Fewer frames a second. Where six frames take longer than 100 ms, all pictures take turns one after another, and one that is 200 ms old is drawn anew whoever's turn it is.
- A thing that falls over, or a house or a piece of the world that loads. Its shadow follows 200 ms later at most, and 100 at 60 fps.
- Cars of a race and of other players. They are drawn one by one like traffic by what the exe says, which a race has to show before the release, TODO-024.
- An AMD, Intel or NVIDIA card and Proton. All of it is plain Direct3D 12 at the lowest level the game needs.
- A build of the game whose bytes differ. It stands down with one line.

## Out of scope

- The picture of the player's own car, 0.06 to 0.08 ms.
- Pictures of 4,096 texels a side.
- The shadows the game computes in the picture on the screen, and those of lamps.

## Decisions

**Is this the best method?** Yes, by what was read and measured on 2026-12-26.

- **The cause.** The game has no notion of a shadow picture that lasts. It clears and draws all three each frame, though the three always have the same width and move in whole texels.
- **The place.** One call hands out all of a picture's place, and the pass, the culling and the lighting follow from it. So an old picture needs one hook there. Its offset is worked out from its two corners in the world, as the game's own function does it.
- **What was measured.** In the lab the kept pictures came back bit for bit in both frames, 6 of 6, at 0.15 ms for all three. Taking turns by three, six and six frames costs 0.54 ms in the forest and 0.48 in traffic, with every thing drawn, against 1.28 and 1.00.
- **Not one of the three in each frame with the game's own culling.** It wins the same, but the game leaves out things whose shadow the camera does not see yet, so shadows would be missing for a moment behind every corner. Drawn whole, a picture is right for longer, and the mirrors get shadows the game leaves out today.
- **Not kept until the camera leaves the box, with new strips at the edges.** The middle of a picture runs with every turn of the camera, the game culls whole pictures and not strips, and the frame that draws anew would stand out.
- **Not a copy of the kept picture under what moves.** It costs 0.03 ms less in all, but the still things would have to be drawn in lists of the mod's own that go to the card before the game's. Putting them together at the end needs no lists and no order.
- **Not lighter models.** The trees in these pictures already are the game's lighter ones.
- **Not a lower setting.** A setting is never shipped as a fix.
- **The weakest point** is telling what moves by how it is drawn. In both captured frames every traffic car was drawn one by one, and nothing says so for all the game has. The replay's pairs of pictures and a drive have to show no shadow that trails its thing.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The rule of who is drawn when, with tests | | agent | done |
| 2 | The hook at the call that places a picture, with tests | | agent | done |
| 3 | The draws one by one heard of and sent to the right picture, with tests | | agent | done |
| 4 | The mod's pictures and putting them together, proven on Windows' software card | | agent | done |
| 5 | The log, the summary and the keys of a test build | | agent | done |
| 6 | The replay's pairs of pictures | | agent | pending |
| 7 | The owner's drive with turns | | agent | pending |

## Changes

- **2026-12-26, 19:41, dropped.** The one drive showed 70.8 fps without the fix and 72.3 with it, 0.29 ms a frame and somewhere between 0.17 and 0.41. That is no large gain, so by the owner's word of 19:28 it was taken out of the branch and never reached 0.5. The code lies as patches in `logs/dropped/still-shadows`, on top of 889ce57.
- **2026-12-26, 19:04, every quality.** The game's tables have no picture above 2,048 texels a side, so the fix works at every setting of the shadows and not only up to the second highest, as the owner had been told.
- **2026-12-26, 19:16, fewer frames a second.** The turns get shorter as a whole and not by each picture's age, since two pictures of one age would come in one frame.
- **2026-12-26, 19:28, one test decides.** The owner wrote "Lets try this only once. Cuz I do not like a patch that affects only a few certain settings in the game. if this saves a boatload of FPS well keep it. Otherwise we'll remove it." So there is one launch, a drive with turns, and the replay's pairs of pictures are left out. He was told that it works at every setting of the shadows and that the estimate is 2 to 3 fps.
- **2026-12-26, 19:18, a view for each picture.** Direct3D's own checks refused one view over all pictures, since the card may write one while it reads another.

## Proof

- The rule is tested as a table of frames, turns, jumps and changes of the settings.
- The hooks are tested against stand ins for the game's functions, bytes checked first.
- On Windows' software card a kept picture with a moving thing on top equals one drawn whole.
- In the lab both captured frames give the game's own pictures back bit for bit with the shipped shader.
- The replay shows the same picture with and without the fix, but for what changes by itself.
- The drive shows the shadows' steps on the card shorter in the turns, no shadow missing or trailing, and more frames a second.
- Only a player's machine can show an AMD or an Intel card.
