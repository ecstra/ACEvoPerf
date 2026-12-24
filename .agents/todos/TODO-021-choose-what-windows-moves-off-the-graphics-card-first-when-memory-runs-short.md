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

A small program with the game's sizes shows that it happens. On 2026-12-24, with 5,377 MB of a budget of 5,128 in use, 6 of 10 new pieces of 70 MB lay off the card and read at 6 GB a second in place of 118, `logs/tools/over-the-budget-measure.rs`. They came back within 12 s after the memory was free again. In the game the frame rate stayed low for the rest of both launches that went past the budget.

## Done when

- A test on the reference laptop takes video memory from outside while the replay runs, and shows what the frame rate does then and after it is given back.
- Where it stays low, the mod sets what goes first and the same test shows the difference. Where it does not, this is closed with the numbers.
