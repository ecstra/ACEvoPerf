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

## What was found

2026-12-26, 13:05 to 13:30, `logs/small-1-20261226/spin.csv` and `threads.csv`.

- Waiting in a loop is little. The game's own thread does it in 7 of 100 looks in the drive and 11 in the replay, and the workers in 0 to 4. The idle ones sleep in Windows.
- The game's own thread takes 73 percent of a core in the drive and 81 in the replay. Eight workers take some 30 percent of one each in the replay.
- So the heat comes from work and not from waiting. The speed run of that replay had the card at 1,605 MHz and 86.5 degrees after 11 minutes of pictures, held by heat in 98 of 100 looks.
- What is worth a look is the work the mod itself adds to the processor, which stands in the bug on the card that waits longer for the processor.

## Done when

- The busiest threads are named with what they do.
- A fix is built and won something, or this is closed with the numbers that say there is nothing to win.
