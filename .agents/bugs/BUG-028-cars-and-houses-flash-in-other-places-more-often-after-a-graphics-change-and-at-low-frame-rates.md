---
name: BUG-028-cars-and-houses-flash-in-other-places-more-often-after-a-graphics-change-and-at-low-frame-rates
kind: bug
description: things in free roam jump to another place for a moment and back, far more often after any graphics change until the game is quit, and more the lower the frame rate
updated: 2026-12-25
links: [bugs/BUG-008-textures-sharpen-late-and-shift-sideways-in-free-roam.md, bugs/BUG-013-some-traffic-cars-slide-with-still-wheels-and-vanish-after-a-crash.md, bugs/BUG-017-things-show-in-the-wrong-place-and-shape-after-a-jump-then-pop-right.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-24
---

## Problem

The owner on 2026-12-24 at 21:04, after supersampling at 150 percent and back. "after the switch back, the texture issues (it spawning in wrong place and popping into the right place, cars going up and down randomly) happened a lot more often."

At 21:20, after 200 percent and back in the next launch. "at low fps, the texture issues (houses, roads, cars, etc... location snapping) happens a lot more than higher fps and after switch-back, the cars are still flashing their location way way more than without switching at all."

## Evidence

- Seen in two launches in a row, one with the code of the shared model memory and one with the fix of BUG-026 on top.
- At 20:34 the same day, with the card standing still for 180 ms every 5 s, "every stutter shifted the textures side to side before settling".
- Of the textures on the screen 0.6 to 0.9 a second got finer before a change, 1.6 at 150 percent, 2.0 at 200 percent and 1.2 to 1.4 after the way back. That is a part of the popping and says nothing of the cars.
- In the second launch models were also short of memory after the way back, BUG-027, which makes houses and roads change their step more often. In the first launch they were not, and he saw it there too.
- 2026-12-25, 09:35, the owner. "Perhaps this snapping (all objects, npcs and cars included) might share a cause with clarity pop-in (houses pop in random detail when closer, easily seen in the replays screenshots). who knows." An object's data holds the number of its detail step beside its place, at `+132`, so one recording can show whether the two come in the same frame.
- The frame rate came back to within 2 fps of what it was both times, so a low frame rate is not what is left after the change.

## Cause

Not known. It gets worse with longer frames and stays after the renderer was built again. Three places fit that and none is proven.

- **The memory the places are handed over in is used again too early**, the first to look at.
- Where the game keeps each moving thing's place of the frame before, which DLSS goes by. On 0.9.1 one frame claimed a camera movement it did not have and DLSS slid the picture along, `docs/history/what-the-c-mod-learned-on-0-9-1.md`. That fits textures that slide and no car that jumps.
- How it works out a car's place between two steps of its physics.

## How a place gets to the card

Read on 2026-12-25 from the 0.10.2 exe and a captured frame. Nothing of it was watched in a running game.

- Cars, people and other things drawn one by one stand in lists, built anew each frame. A list has its things at `+0x00`, 120 bytes each, and their places at `+0x18`, 132 bytes each with the place now and the place in the last frame. `0x1FA1850` takes the room for a list's things and `0x1FEEB00` writes them there. Houses, roads and plants go another way, as instances of 32 bytes that `0x20EDD50` hands to a store on the card.
- A shader takes such a thing's data from a constant buffer of 192 bytes, its place now, its place in the last frame at `+64`, some marks at `+128`, its detail step at `+132` and its bounds at `+160`. In the captured frame of the Nürburgring 2,640 draws took it from one buffer, `immediateUploadChunk0`, 256 bytes apart.
- There are two such buffers, at `+0x148` of the streaming object, with a count of frames behind the pointer at `+0x158` that picks one of the two. Whoever needs room takes it with `0x1E9FA30`, which adds to the buffer's own mark at `+0x10`, and writes straight into it. The card reads it from there.
- The start of a frame, `0x1F1C0D0`, waits until the card is done with the frame before the last. Then `0x1EA0F10` moves the count on and sets the mark of that buffer back to none. The end of the frame notes what to wait for at `0x1F1CE0F`. Two buffers and a wait for two frames fit each other, so **what is written between a frame's start and its end is safe**.
- **What is written after a frame's end is not.** It goes into that frame's buffer and is drawn by the next frame. The buffer is emptied one frame later, after a wait for the frame before, while the card may still draw the one that uses it. The next frame then writes other objects' places over it. That would show things in other places for one frame, and more the longer the card is behind. Whether anything is written then is not known.
- The first start of a frame after the streaming object was made skips the move, `0x1EA1025`. A graphics change moves the count on twice, `0x1EA3F20`, which leaves it as it was. So nothing read so far says why a graphics change makes it worse.

## How to find it

Pictures every 2 s cannot show a thing that is out of place for one frame. A development build can write down two things for every frame.

- How far the buffer's mark is at the end of a frame and how far it is as the buffer is emptied. Any difference is something written in between.
- Each thing's place and its place of the last frame, as the lists have them. One that leaves for a frame and comes back was written wrong by the game. If none does while the owner sees it, the card got it wrong.
- Each write of instances with its place on the card, for houses and roads.

BUILD-034 is that build.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Pictures of the replay before a graphics change and after it in one launch, held against each other, to see whether it shows there and what moves | | agent | skipped |
| 2 | The buffers of the last frame's places, read from the game's code around the making of a renderer | | agent | done |
| 3 | A fix spec for the owner's ack | | agent | pending |
| 4 | A development build that writes down what is written after a frame's end and every moving object's place, and one launch with a graphics change in it | | agent | pending |

