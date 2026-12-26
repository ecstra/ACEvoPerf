---
name: TODO-031-what-the-processor-does-while-it-waits-and-the-heat-it-makes-for-the-card
kind: todo
description: in more than half of a drive the owner's card is held back by heat and loses 6 to 8 percent of its clock, so processor work that wins nothing costs frames too
updated: 2026-12-26
links: [docs/research/where-the-corners-go.md, plans/free-roam-at-80-fps.md]
author: ecstra
editor: ecstra
status: open
by: agent
area: render
born: 2026-12-26
---

## What

On a laptop the processor and the card share their cooler. In the owner's drive of 2026-12-26 10:12 the card's driver held its clock at 1,642 MHz for heat, where it runs at 1,747 below 86 degrees, in 113 of 212 busy seconds. That is about 0.9 ms of a frame in the forest. If the game's threads spin while they wait, less of that would give the card its clock back, on every laptop and with no change to the picture.

- Record how much of the processor each of the game's threads takes in a drive, `logs/tools/threadcpu.py`, read from outside.
- For the ones that are busy in every frame, read in the exe whether they work or wait in a loop.
- Weigh it in one replay with and without, by the card's clock and heat as well as by the frame rate, since it takes minutes until the card is hot.

## Done when

- The busiest threads are named with what they do.
- A fix is built and won something, or this is closed with the numbers that say there is nothing to win.
