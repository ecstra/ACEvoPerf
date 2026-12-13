---
name: reference-machine
kind: memory
description: the RTX 3060 Laptop 6 GB test laptop, its display path since 2026-10-16 and its thermal throttle
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
type: project
---

The reference machine is a laptop with an RTX 3060 Laptop GPU (6 GB) beside an AMD integrated GPU,
no MUX switch, 16 logical processors and 32 GB of RAM with a 38.7 GB commit limit, running the game at 1920 by 1080 with a 5226 MB video
memory budget.

Since 2026-10-16 the monitor connects over USB-C to DisplayPort on a port the NVIDIA GPU drives, so
the game renders and presents on one GPU. Before that every frame was copied to the AMD GPU for
display, so frame rates from either side of that date do not compare.

The GPU reaches about 87 °C within two minutes of driving and then throttles near 1500 MHz against a
1927 MHz peak, hiding any smaller change. Check the clock and throttle reasons in every measured
window and cool the card to the same temperature before each launch of a pair.

