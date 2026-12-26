---
name: TODO-020-everything-a-player-sees-is-ready-before-the-release-of-0-5
kind: todo
description: a proper changelog, a better readme, the Overtake page, a GitHub page, a trailer, a before and after comparison and tags that say what was tested on which card, all done before 0.5 goes out
updated: 2026-12-24
links: [todos/TODO-004-the-0-5-readme.md, todos/TODO-018-a-test-round-on-other-cards-before-the-release.md, plans/rust-rewrite-for-0-10.md]
author: ecstra
editor: ecstra
status: open
by: agent
area: release
born: 2026-12-24
---

## What

The owner on 2026-12-24 at 18:04, "log it now before I forget, before release, we are ensuring our changelog is proper, we have better readme, update the page on overtake, create a new github pages for this mod, create a trailer for this mod, have before and after comparision (visuals, performance and resources) and have tags this time (so we tell that this was all tested on 6GB vram mobile rtx 3060 and working on other vram cards is not guaranteed or something?)"

- **Changelog:** one line for each symptom a player saw, in plain words, checked against what is proven.
- **Readme:** the better one of TODO-004.
- **Overtake page:** the text and the pictures drafted here, put online by the owner.
- **GitHub page:** a site of its own for the mod, new.
- **Trailer:** cut from recordings the owner makes, or from the same replay without and with the mod.
- **Before and after:** visuals, performance and resources, from passes of the same replay on the same machine. The testbench already gives the pictures, the frame rate and the memory of both.
- **All of the mod on against off**, on one screen, in VR and on three screens. The owner on 2026-12-26 at 21:32, "we must do a full mod on vs off comparision on all (Normal, VR, Triples) later on (when mod is fully done, just before release, it'll be great for PR, with caveats ofc since it's simulated VR and triples)". The lines `stereo` and `triple` of a test build draw both on a normal screen. For off, the same test build leaves every fix out, since the game alone saves no replay of free roam. Every number of the two says that no headset and no second screen was there.
- **A normal drive with and without the mod**, beside the replay. The owner on 2026-12-26 at 21:43, "we also need to check the FPS in normal drive as well (with and without mod, perhaps it has increased there as well who knows.... After the entire mod ofc)". With traffic no such run exists yet. Here off can be the game with no mod at all, since a drive needs no replay to be saved.
- **The caveat is his too**, in the same message, "We acknowledge it so no one is tricked into thinking this will definitely work on their card or machine."
- **Tags:** what was tested on which card, memory size and resolution. The reference is an RTX 3060 laptop card with 6 GB at 1080p. Whatever TODO-018 brings in from players' cards is added, and the rest is marked as not tested, never as guaranteed.

## Done when

- Each of the seven is there and the owner has read it.
- No number or claim in them goes beyond what was measured, and each names the machine it was measured on.
- No picture or video shows the owner's name or Steam account.
