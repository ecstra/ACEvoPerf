---
name: rust-rewrite-for-0-10
kind: plan
description: rewrite ACEvoPerf in Rust against 0.10, aiming at fixes, smoothness, quality of life, frame rate and 6 GB cards
updated: 2026-12-24
links: []
author: ecstra
editor: ecstra
status: open
by: owner
born: 2026-12-13
---

## Why

The owner set it in these words.

- "This is going to be a proper rust re-write"
- "a rust rewrite + 0.10 (not one after the other) and it goes to the same repo"
- "with this version of the mod, we are directly aiming at fixes, smoothness, QoL and performance (FPS, 1%) directly. + making it work on 6GB cards even more properly as compared to last time."

0.10 already carries every fix of the C++ mod, so the rewrite starts close to blank and goes after what 0.10 still gets wrong, free roam above all.

## Order

The owner set the order on 2026-12-13, the hang first and the research for performance alongside it.

1. The hang after free roam, BUG-001.
2. The memory pools' sizing on 6 GB cards.
3. A check for leaks over a long session.
4. Possibly a first release here.
5. Streaming diagnostics through the DirectStorage proxy, which also answer the car upload and texture leads.
6. Load times, the startup pipeline preload and the free roam car upload first.
7. GPU time per pass through PIX, then the performance fixes it points at.
8. DLSS smearing around the car.
9. The frame generation add-on, once the owner gives the go.
10. The release.

The ranked leads are in the performance leads doc.

On 2026-12-22, with the hang fixed and the GPU time measured, the owner agreed to a new order with "yes the order looks right".

1. The texture pool that shrinks after a graphics change and never grows back, BUG-002 and step 4 below.
2. Hidden objects and hidden terrain, the first two steps of the plan `free-roam-at-80-fps`. One drive checks both this and the pool.
3. Winning back wasted video memory for the textures, from `docs/research/where-the-video-memory-goes-2026-12-22.md`, with the check for leaks over a long session. The allocator for the small mesh buffers, a texture pool that grows and shrinks and the 90 percent the game stops at are one piece of work, as that doc's last section lays out.
4. The rest of the plan `free-roam-at-80-fps`.
5. Load times.
6. DLSS smearing around the car.
7. Better looks as an option, DEC-008, then the frame generation add-on last.

There is no early release. The owner said on 2026-12-22, "we arent releasing till we have everything properly".

On 2026-12-22 at 21:23, with the first two steps merged, the owner asked to "lay our options and have a proper roadmap now", after "We really have to take it one at a time". He agreed to the first three at 21:30, "So jam -> VRAM allocator (and vram things) and then stable 80", and the rest is still under discussion. Each step is a branch of its own, driven and merged before the next one starts.

1. Done on 2026-12-22 with BUILD-020. The texture pool that jams, BUG-011 and the jam in BUG-002. It is small, and it stands behind the loading screen that never ends and the freeze on leaving free roam. It may stand behind the maps that stop loading, the ground over the road and the traffic with still wheels too, BUG-012, BUG-004 and BUG-013, which are checked again right after it.
2. The video memory that lies unused or wasted, for sharp textures, BUG-002 and BUG-008, with the check for leaks over a long session.
3. A stable 80 fps, the 1 percent low too, through the plan `free-roam-at-80-fps`. The second check for hidden things comes first, which also ends the late strips behind traffic, then the forests and villages, then the crowd of BUG-014.
4. Load times, the white window at launch of BUG-010 and the 25 s of a free roam load.
5. What is left of the small faults, the small map that flashes, the dark veil and the DLSS smearing around the car, BUG-009 and BUG-007.
6. Better looks as an option, DEC-008, the distant shadows, light and grass above all.
7. The frame generation add-on, and then the release.

On 2026-12-23 the owner put the testbench before the second step, and on 2026-12-24 the crash of the graphics card, BUG-015, was fixed on the way with BUILD-023. He confirmed the order from there on 2026-12-24, "no, lets do comparision first?". First the comparison of two passes of one replay, BUILD-024. Then the ground that loads only near the car, BUILD-021, which starts the second step. Then what the replay showed, one at a time, BUG-004, BUG-017, BUG-018, BUG-019 and TODO-015. The first two are done since 2026-12-24, and the blurry car park of BUG-021, which showed in the pass for the second, goes with BUG-004.

On 2026-12-24 at 17:37 the owner put the rest of the second step first, "should we not pause "road" fix and do vram fix now and then proceed with the rest?". The cause of BUG-004 is found and its fix is planned in BUILD-026, a draft that waits. The order from here is the small mesh buffers that waste about 460 MB, first the ones the card only reads in BUILD-027 and then the ones it writes to, the texture pool that uses what stays free, the car pictures of BUG-022 and the 468 MB of the player's own car. After them come the roads of BUILD-026 and then the rest as above.

On 2026-12-25 at 13:18 the owner put what jumps before all else, "arent we doing the road and world fix first?", and at 15:55 he asked "whats the new order now? I feel we are drifting a bit...". At 15:56 he agreed to this one, "Yeah this is fine. We can proceed with this."

1. The world and the cars that jump, BUG-028, and the stutters that turned out to be a part of it, BUG-034. The driver's lock is the last piece of it. Smaller stutters wait for step 4. Then he is asked for the merge of `fix/things-that-jump-out-of-place`.
2. Houses that swap to a painted picture up close, BUG-031.
3. Trees and shadows that pop in, BUG-032.
4. A stable 80 fps, the forests first, with the ground that shows through far roads right before it, BUG-004 and BUILD-026.
5. Load times.
6. The other visual faults, BUG-002's blurry fire truck among them, then the small extras of TODO-025.
7. Better looks, then the frame generation.
8. The texture memory in blocks, TODO-023, then online and races, TODO-024.
9. The release.

On 2026-12-25 at 21:18, after two ways to fade what pops in had failed, the owner set the second and the third aside. "lets drop it then. only a custom renderer can fix it properly and our tools arent setup properly for this yet. Lets move on to something else instead of popin. Something that the mod needs to do now." So BUG-031 and BUG-032 wait for a renderer of our own, and the fourth is next. The road near the car has mostly kept its detail since BUILD-027, and only far roads still show patches of ground, so the forests are proposed before BUILD-026.

On 2026-12-25 at 21:24 he had the first taken off as done and the two that pop in made one. "finally, we are at step 4." This is the order in force.

1. A stable 80 fps with traffic, never below 70 in the toughest places, plan `free-roam-at-80-fps`.
2. Load times.
3. The other visual faults, BUG-002's blurry fire truck and the ground that shows through far roads among them, BUG-004 and BUILD-026, then the small extras of TODO-025. At 21:25 he took the ground for done, and near the car it mostly is.
4. Better looks, then the frame generation.
5. The texture memory in blocks, TODO-023, then online and races, TODO-024.
6. The release.

Set aside until there is a renderer of our own, houses, trees and shadows that pop in, BUG-031 and BUG-032.

BUG-003 is only watched, since it did not come back.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | the foundation, Agent Setup as a project, the rules, slim docs and an empty workspace | BUILD-001 | owner | done |
| 2 | The proxy passing everything through on 0.10.1, with the diagnostics crate and a log of the game's DLSS calls | | owner | done |
| 3 | Measure free roam on plain 0.10.1, frame times, 1 percent lows, loading phases and video memory | | owner | done |
| 4 | Video memory on 6 GB cards, pools sized from what is free at each load or settings change and never growing back, and the free roam load hang after it | | owner | pending |
| 5 | Shorter loads, free roam first | | owner | pending |
| 6 | Free roam smoothness, frame rate and 1 percent lows | | owner | pending |
| 7 | DLSS smearing around the car and its antennas in chase cam | | owner | pending |
| 8 | DLSS frame generation on RTX 20 and 30 cards as a separate opt in add-on, once the owner gives the go | | owner | pending |
| 9 | The release, readme, changelog and zip, then this history appended to the ACEvoPerf repository with the C++ files dropped | | owner | pending |
| 10 | time each render step on the GPU in the development build, first in the order DEC-007 set | BUILD-010 | agent | done |
| 11 | tell the player once when the game version is unsupported, the message DEC-007 asks for | BUILD-011 | agent | done |
| 12 | bring the mod's patches to 0.10.2 through a table per game build | BUILD-013 | agent | done |

## Done when

The Rust ACEvoPerf is out for 0.10, every shipped fix proven by the owner's launch on 0.10, and this repository's history lives on in the ACEvoPerf repository.
