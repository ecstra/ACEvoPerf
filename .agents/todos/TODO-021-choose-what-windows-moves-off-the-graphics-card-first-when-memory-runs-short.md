---
name: TODO-021-choose-what-windows-moves-off-the-graphics-card-first-when-memory-runs-short
kind: todo
description: where another program takes video memory while the game runs, Windows moves some of the game's off the card, and nothing says what should go last
updated: 2026-12-24
links: [build-specs/BUILD-028-the-texture-pool-takes-what-the-card-has-left.md, todos/TODO-018-a-test-round-on-other-cards-before-the-release.md]
author: ecstra
editor: ecstra
status: open
by: agent
area: memory
born: 2026-12-24
---

## What

Since BUILD-028 the game uses more of the card, about 92 percent of its budget on the reference laptop in place of 83. A browser or a recorder that takes memory while a player drives can push it over. Windows then moves some of the game's memory off the card, and the frame rate may stay low until the game is started again.

Direct3D lets a program say which memory matters most, `ID3D12Device1::SetResidencyPriority`. Models, shadows and the picture itself would be kept, and the pictures of the menu could go first.

First measure whether it happens, since nobody has seen it yet. In the launch of 2026-12-24 the card's work on shadows rose to 2.9 times after a new texture pool, which may have been this or the ground that was gone.

## Done when

- A test on the reference laptop takes video memory from outside while the replay runs, and shows what the frame rate does then and after it is given back.
- Where it stays low, the mod sets what goes first and the same test shows the difference. Where it does not, this is closed with the numbers.
