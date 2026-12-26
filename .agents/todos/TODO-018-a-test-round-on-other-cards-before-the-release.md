---
name: TODO-018-a-test-round-on-other-cards-before-the-release
kind: todo
description: every fix is tried by players on NVIDIA, AMD and Intel cards from 6 to 24 GB and above 1080p before anyone else gets it, since the reference laptop is one card at one size
updated: 2026-12-26
links: [docs/history/what-the-c-mod-learned-on-0-9-1.md, plans/rust-rewrite-for-0-10.md]
author: ecstra
editor: ecstra
status: open
by: owner
area: release
born: 2026-12-24
---

## What

The owner on 2026-12-24 at 13:04. "We must ensure that this works on all cards (nvidia, amd) at all VRAM levels (6, 8, 12, 16, 24) and at all resolution right? My card cant handle more than 1080p at 6gb vram, but just saying. So no one downloads it and complains \"not working\" like 0.4?"

On 2026-12-26 at 19:41 he wrote the whole list of what "all our fixes must work across", which is "All Settings", "All PCs (CPU, GPU)", "All Sizes of GPUs", "All sizes of RAM", "Windows, Linux", "Normal, VR", "All Resolution" and "With or without DLSS or DLAA or any upscalers", and added "lmk if im missing any more". It stands in the project's rules.

A release candidate goes to a few players first, picked so each line has at least one.

| | Wanted |
|---|---|
| Card | GeForce RTX 20, 30, 40 and 50, Radeon RX 6000, 7000 and 9000, one Intel Arc |
| Video memory | 6, 8, 12, 16 and 24 GB |
| Processor and RAM | Intel and AMD, 6 cores and up, 16 and 32 GB |
| Resolution | 1080p, 1440p, 4K, ultrawide or triple screens |
| System | Windows 11, Windows 10, Linux through Proton with one Radeon |
| VR | one headset at least, and one with the four views of `XR_VARJO_quad_views` if one can be found, since the two close ones stay black on a normal screen |
| Upscaling | DLSS, DLAA, FSR, XeSS where the game has it, none, and MSAA |
| Settings | the lowest and the highest of each, once each |

These were named to him as missing from the list, and at 19:48 he wrote "Yeah add those too." Multiplayer, races, replays and the garage beside free roam, night, rain and every track, frame generation, HDR and capped frames, overlays and other mods beside ours, slow disks, sessions of hours, and an update of the game.

Each plays free roam for ten minutes over many roads, a car reset, a race with a full grid, a graphics change and a clean exit, and sends the mod's log. The log has to name the card, its driver, the video memory and its budget, the resolution, and for each fix whether it is on, stood down or was left out and why.

## Why

The reference machine is one laptop with an RTX 3060 of 6 GB at 1080p and a small AMD graphics chip. What the memory fixes do on a card with more room was never seen on 0.10, and the old mod's sizes that fitted 6 GB left cards of 12 GB and more with less than the game gives itself, with hangs on some.

- Sizes that follow the budget are to be proven at each budget by tests, 6 to 24 GB, before the round, so the round finds the odd case and not the plain one.
- The game's texture pool goes up to 3,072 MB on 16 GB and 6,144 on 24, by its own table. The owner on 2026-12-26 at 22:30, "We must ensure all our fixes work on all cards properly (if its broken annywhere cuz of this assumption, i dont think it will be but still...". Every fix that counts tiles or sizes was read through at once and none takes a small pool for granted. What is left is one launch into the menu with all fixes on and the game told of 16 GB, as `logs/diag-5080/told-of-16gb.patch` does it, and the players' own.
- Under Proton the budget reads as the whole card, so a rule built on it overfills the card there.
- Hiding what is not seen and all shaders of our own run other code on each maker's driver.

## Done when

Every line of the table has a log of a real player in which every fix is on or says why not, no fault of the mod is open from it, and the readme names what was tested.
