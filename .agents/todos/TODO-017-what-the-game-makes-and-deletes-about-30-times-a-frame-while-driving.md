---
name: TODO-017-what-the-game-makes-and-deletes-about-30-times-a-frame-while-driving
kind: todo
description: while driving in free roam the game gives back some 2,200 texture and buffer numbers a second, about 30 a frame, and whatever it makes and deletes each time costs the processor time that the stable 80 fps needs
updated: 2026-12-24
links: []
author: ecstra
editor: ecstra
status: open
by: agent
area: render
born: 2026-12-24
---

## What

The fix for the graphics card fault counts every number of a texture or buffer the game gives back. In the owner's drive of 2026-12-24, session `entries-3-drive-20261224`, that were 12,000 to 33,000 in every 10 s of driving, about 30 a frame. Streaming alone hardly explains so many, since a texture keeps its number while its detail changes. So the game may make some views or buffers anew on every frame and delete them right after.

One such place was read on 2026-12-24. Each person or other model that bends gets its skeleton copied to the card in every frame it is drawn, `0x1EABEF0`. After each copy the game gives back the skeleton's two numbers, at `0x1EAC130` and `0x1EAC13D`, takes two new ones and makes both views again. The frame captured on 2026-12-22 copied 75 skeletons. How many of the 30 a frame come from here has to be counted.

## Why

Making and deleting a buffer or a view costs the processor time. If a few places in the game's code make most of them, keeping those from frame to frame would be work saved with the same picture. It may also be nothing worth the while, which a count by place would show.

## Done when

- A development build has counted for one drive which places in the game's code hand the numbers back, and what they cost.
- Either a build spec for keeping them, or a line in `docs/research/tried-and-dropped.md` that says why not.
