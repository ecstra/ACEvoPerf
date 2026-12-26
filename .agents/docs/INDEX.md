---
name: docs-index
kind: doc
description: index of the knowledge library, one line per doc
updated: 2026-12-26
links: [INDEX.md]
---

# Docs Index

The knowledge library, one line per doc, grouped by category folder.
Built by the brain tool from the folder it lists.

## foundation

- [proxy-load-order](foundation/proxy-load-order.md), how the game loads dstorage.dll as a forwarder to dstoragecore.dll, what the old proxy wrapped and when each part ran, with the 0.10.1 timing

## history

- [what-the-c-mod-learned-on-0-9-1](history/what-the-c-mod-learned-on-0-9-1.md), the C++ mod's findings on 0.9.0 and 0.9.1, topic by topic, with what 0.10 changed and whether each still applies

## ops

- [building-the-culling-shader](ops/building-the-culling-shader.md), how the mod's own culling shader is compiled, signed and tested after a change to its source
- [game-logs](ops/game-logs.md), where the game keeps its logs and which lines matter, checked on 0.10.1, and how the mod's own log reads
- [measuring](ops/measuring.md), how to record a run with the development build and PresentMon so frame times and memory line up
- [reading-the-game-s-code-and-memory](ops/reading-the-game-s-code-and-memory.md), how the debugger and acevo-tools read a hung game, a dump and the exe, as the hang and the pool sizing were read
- [the-bench](ops/the-bench.md), how captured frames are taken, added and played with one of our shaders in place of the game's, and how the table is read
- [where-the-game-keeps-its-files](ops/where-the-game-keeps-its-files.md), the game's install, package, settings, logs and caches, with no personal path, and how acevo-tools reads them

## research

- [engine-practices-for-open-world-frame-rate](research/engine-practices-for-open-world-frame-rate.md), what well regarded engines do for open world rendering, loading and frame pacing, ranked for 0.10 free roam on a 6 GB card
- [free-roam-baseline-2026-12-13](research/free-roam-baseline-2026-12-13.md), frame times and memory of the first measured free roam run on 0.10.1, GPU bound at 17 ms with video memory under budget
- [free-roam-frame-capture-2026-12-22](research/free-roam-frame-capture-2026-12-22.md), what one free roam frame is made of from PIX, with hidden objects, needless terrain and unshared vertices holding about half of its geometry time, and what replaying the frame without them saves
- [free-roam-gpu-steps-2026-12-17](research/free-roam-gpu-steps-2026-12-17.md), the GPU time of each render step on 0.10.2, the Nürburgring against free roam, from the first launch of the GPU timer, with the world's geometry passes holding most of the gap
- [free-roam-vegetation-split-2026-12-17](research/free-roam-vegetation-split-2026-12-17.md), what grass, vegetation wind, far trees and all small vegetation cost of free roam's geometry passes, one setting at a time from one parked view on 0.10.2
- [game-0-10-changes](research/game-0-10-changes.md), what 0.10 changed for the mod, from the 0.10.1 logs and files and the patch notes
- [how-games-hide-a-model-that-changes-its-detail](research/how-games-hide-a-model-that-changes-its-detail.md), what papers and other games do so that nobody sees a model swap, and what of it a mod can use, read on 2026-12-25 for the houses
- [lighter-content-through-the-package](research/lighter-content-through-the-package.md), how the mod could hand the engine lighter versions of its own meshes and materials, the free roam forests first, built on the player's machine, from the 2026-12-16 research
- [loading-and-stutter-leads](research/loading-and-stutter-leads.md), what could shorten the startup wait and loads and remove hitches during play on 0.10.1, ranked, from the 2026-12-16 research
- [one-drive-with-and-without-the-mod-2026-12-24](research/one-drive-with-and-without-the-mod-2026-12-24.md), the same five minute drive played as a replay with every fix left out and with every fix on, 54 against 71 frames a second, 153 of 153 places faster, and the textures that go missing without them
- [performance-leads-on-0-10-1](research/performance-leads-on-0-10-1.md), ranked leads for frame rate and load times on 0.10.1, with the free roam baseline's Ultra view distances and the startup pipeline preload
- [ranked-methods-for-free-roam](research/ranked-methods-for-free-roam.md), every method found for making the free roam frame cheaper, ranked by what a replay of the owner's own frame measured first and by other games' numbers after, from the 2026-12-22 capture and two web searches
- [replacing-render-steps](research/replacing-render-steps.md), which of the game's render steps a mod could replace or make cheaper, how it finds them with no markers, and what other games measured, from the 2026-12-16 research
- [speed-beyond-the-render-frame](research/speed-beyond-the-render-frame.md), leads outside the GPU frame, on full grids, heat, loading, joins, stutters, memory and pacing, with how to measure each on EVO first
- [staying-working-across-game-updates](research/staying-working-across-game-updates.md), how long lived mods survive frequent game updates and tell players when they cannot, and the mechanism recommended for ACEvoPerf, from the 2026-12-16 research
- [streaming-ahead-of-the-car](research/streaming-ahead-of-the-car.md), the road and racing line data the game ships, where a predicted position could enter its streamers, and what that fixes, from the 2026-12-16 research
- [the-four-fixes-in-the-game-2026-12-22](research/the-four-fixes-in-the-game-2026-12-22.md), the first drives with the pool, decompression, culling and ground changes against the old version the same day, free roam from 53 to 71 fps, and a crash of the pool fix's own that was since fixed
- [tried-and-dropped](research/tried-and-dropped.md), one line each for what the C++ mod tried on 0.9.1 and dropped or proved useless, and why
- [video-memory-practices-for-4-to-6-gb-cards](research/video-memory-practices-for-4-to-6-gb-cards.md), how engines and platform guidance manage video memory, streaming and pools, ranked for 0.10 on 4 to 6 GB cards
- [visual-upgrades-for-later](research/visual-upgrades-for-later.md), which upgrades to the game's look a mod could add from outside, what they cost and what Custom Shaders Patch and others teach, kept for after 80 fps
- [what-is-left-after-the-hidden-triangles](research/what-is-left-after-the-hidden-triangles.md), the search for the next big step on 2026-12-26, what four promising ways won when they were measured, why lighter models, a second queue and cheaper lighting are not it, and what is left
- [where-the-corners-go](research/where-the-corners-go.md), what the card spends the two drawing steps on in three captured frames, which triangles never reach the screen, and what a check of single triangles wins there, measured on 2026-12-25
- [where-the-video-memory-goes-2026-12-22](research/where-the-video-memory-goes-2026-12-22.md), what fills the video memory in one free roam frame and one Nürburgring frame, with about 460 MB of free roam's lost to small mesh buffers rounded up to 64 KB, and the texture pool caught at half its size after a graphics change

## systems

- [content-package](systems/content-package.md), the content.kspkg layout, its 64 MB table, slot format, hash and XOR key, which still read on 0.10.1
- [directstorage-and-video-memory](systems/directstorage-and-video-memory.md), the queues, the staging buffer, tiled textures and how the engine sizes the tile pool and mesh budget from what is left, with what 0.10.1 logs
- [engine-flags](systems/engine-flags.md), the engine flags, why the command line cannot set them, how the C++ mod found and wrote their storage, and the harmful or dead ones
- [how-a-model-steps-through-its-detail](systems/how-a-model-steps-through-its-detail.md), where the game keeps a model's steps of detail, how it fades between two of them, how a draw gets its program and pipeline, and what the mod does so that solid models fade, read on 0.10.2
- [how-the-game-draws-several-views-and-smooths-edges](systems/how-the-game-draws-several-views-and-smooths-edges.md), the views of a headset and of several screens in one depth, both eyes at once, the samples of MSAA and where a pass of few draws goes, as read from 0.10.2
- [how-the-game-draws-the-car-s-mirrors](systems/how-the-game-draws-the-car-s-mirrors.md), how the game picks, plans, draws and smooths the pictures in the car's mirrors, and what the mod changes of it
- [how-the-sun-s-shadows-are-drawn](systems/how-the-sun-s-shadows-are-drawn.md), how the game places, culls and draws the pictures of the sun's shadows, how the lighting reads them, how what moves differs from what stands still, and what the lab measured of keeping them
- [package-override-layer](systems/package-override-layer.md), how the C++ mod served loose files in place of package entries through file hooks and virtual offsets in the table
- [physics-and-the-frame](systems/physics-and-the-frame.md), how the physics' steps of 3 ms and the traffic reach a frame on 0.10.2, what a car's data holds, how traffic is set on the ground, and what the mod changes in each
- [replays](systems/replays.md), how the game records, saves and plays back a drive on 0.10.2, and how each mode says whether it is recorded, which free roam answers with no
- [session-leak](systems/session-leak.md), the reference cycle that kept every finished session in memory on 0.9.1, how the C++ fix broke it, and how to check 0.10
- [settings-files](systems/settings-files.md), where user data lives, settings files as bare protobuf with the schema in the exe, and the fields 0.10.1 added and removed
- [shaders-and-pipelines](systems/shaders-and-pipelines.md), where the game's 1,619 shaders live, what dxcompiler.dll really does, how pipelines are built at startup and during play, and what a replaced shader needs, read on 0.10.1
- [texture-numbers](systems/texture-numbers.md), how shaders find textures by number on 0.10.2, how the game gives a deleted one's number back, and how the ground's materials name theirs
- [texture-streamer](systems/texture-streamer.md), how the texture streamer shares out the pool on 0.10.2, why the ground runs it over, and the 0.9.1 findings still to recheck
- [the-free-roam-ground](systems/the-free-roam-ground.md), how the game places, culls and stores the free roam terrain, read from the 0.10.2 exe and package, with every address the hidden ground work needs
- [the-game-s-threads](systems/the-game-s-threads.md), how the game splits the processor among drawing, physics and loading, how jobs and passes are handed out, when the card gets a frame's work, and what the mod changes in each
- [ui-engine](systems/ui-engine.md), the Cohtml essentials a UI fix needs, selector matching and invalidation costs, the view rotation and the hazards

## writeups

- [the-hang-when-leaving-free-roam](writeups/the-hang-when-leaving-free-roam.md), a dated write-up for players and Kunos of why 0.10.1 could hang leaving free roam, how it was found and how ACEvoPerf deals with it
