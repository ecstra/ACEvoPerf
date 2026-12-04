---
name: docs-index
kind: doc
description: index of the knowledge library, one line per doc
updated: 2026-12-04
links: [INDEX.md]
---

# Docs Index

The knowledge library, one line per doc, grouped by category folder.
Built by the brain tool from the folder it lists.

## foundation

- [proxy-architecture](foundation/proxy-architecture.md), what the proxy DLL does, in load order, and where each piece lives in the source

## ops

- [build-and-release](ops/build-and-release.md), how to build, install, uninstall, package and publish the mod, the first releases cut on 2026-09-06, Overtake as the front door and GitHub as the mirror
- [public-docs](ops/public-docs.md), how the readme, the changelog, the readme in the zip and the release notes are written, for players who have never seen the code, and how the next version is tracked, set on 2026-09-15 after the owner called the old ones AI slop
- [telemetry](ops/telemetry.md), the log and CSV files the mod writes, their columns, and the external GPU sampler
- [tools](ops/tools.md), the Python tools in tools/ and what each command does

## research

- [directstorage-1-3-2026-09-12](research/directstorage-1-3-2026-09-12.md), the DirectStorage runtime taken from 1.2.3 to 1.3.0, the forwarder and core split, the attempt that shipped and silently did nothing, what the changelog really offers this game, why merging the texture requests is impossible, and BypassIO measured to be live and to not matter
- [engine-flags-in-game-2026-09-12](research/engine-flags-in-game-2026-09-12.md), three parked runs measuring the never used engine flags that bear on frame rate, global illumination costs 3.2 percent and 416 MB of video memory and neither half is reachable without switching it off, the probe count is a dead knob, log_pso_on_creation emits nothing in the release build
- [frame-time-mod-against-passive-2026-09-13](research/frame-time-mod-against-passive-2026-09-13.md), a controlled pair on the undervolted reference card puts the mod's frame time cost at 3.8 percent parked and 8 percent on a lap against the mod fully passive, and most of it is mesh detail the canonical 1433 MB mesh budget loads, which a 366 MB budget gets back unseen but by starving the mesh streamer, frozen on the GP and churning 2 GB a lap at the Red Bull Ring, so no budget size fixes it
- [free-roam-unlock-2026-09-06](research/free-roam-unlock-2026-09-06.md), the Free Roam mode hidden in 0.9.0 was found behind a password gate, switched on for an afternoon and driven, then dropped because the package stops at the Nürburgring complex, the mechanics and the content picture for whoever comes back to it
- [ghost-car-2026-09-06](research/ghost-car-2026-09-06.md), the ghost car behind the ghostcar_enabled flag in 0.9.0 records, saves, loads and samples a lap every frame, and nothing in the exe turns the sampled pose into a car on track, tested with two sessions and read out of the disassembly, dropped
- [lap-2026-09-05-nordschleife](research/lap-2026-09-05-nordschleife.md), what one full Nordschleife lap with telemetry showed about frame rate, streaming, VRAM, CPU and GPU
- [memory-creep-2026-09-14](research/memory-creep-2026-09-14.md), BUG-016's deep dive with no new run, the census read again with VRAM taken out shows a one time heap fill with the first track and then about 110 MB a track the game really keeps, the heap's own free count overstates, no heap lever from a DLL is worth shipping, the VRAM overhead spike is placement the next load reuses, and page file space is the only cost found
- [mesh-level-of-detail-2026-09-14](research/mesh-level-of-detail-2026-09-14.md), TODO-022's deep dive with no new run, how the engine sizes the mesh budget, how the mesh streamer loads and how the renderer picks the level it draws, showing the 1433 MB budget's frame cost is the detail the meshes are authored with and not an engine fault, plus the launch option that makes the engine log its own mesh streamer and a plan for the untested last 1 percent
- [mod-cost-2026-10-16](research/mod-cost-2026-10-16.md), four parked pit box launches on the reference machine with PresentMon and the GPU sampler, the mod against no mod, without the responsive UI and without the pool flags, showing the mod costs about 6 percent of frame rate there and that it is graphics card work on the detail the game would otherwise have dropped, not the UI fixes and not the presentation path
- [moddability](research/moddability.md), how Assetto Corsa EVO 0.9.0 is built and what a mod can realistically change
- [one-percent-low-hunt-2026-09-05](research/one-percent-low-hunt-2026-09-05.md), nineteen instrumented laps into the gap between the average and the 1 percent low, what each one measured, what was ruled out and what remains
- [one-percent-lows-2026-09-14](research/one-percent-lows-2026-09-14.md), BUG-009's deep dive with no new run, the slowest frames are the present path through the integrated GPU coupled to the previous frame's GPU end, spread out renderer code, and a phase locked ripple from the game updating one UI view per frame in rotation, not a lock or a job, with Reflex already evening the long short alternation, no processor shortage, and two runs that need no build, its integrated GPU reading overturned on 2026-09-15 by a desktop with the same gap
- [optimisation-deepdive-2026-09-12](research/optimisation-deepdive-2026-09-12.md), eighteen agents across eight angles hunting optimisation outside streaming and VRAM, then every kill re-verified by hand, 24 killed for good and 9 sent back to unresolved of which the DLSS one then closed, the engine is well built and the live leads both sit on one serial chain at the end of a session load, the dynamic track preset and a duplicated tyre build
- [pso-cache-ab-2026-10-08](research/pso-cache-ab-2026-10-08.md), three launches on the reference machine measuring what the game's pipeline cache buys, about 4 to 5 s off a track or menu load once the cache file exists and one fewer stutter cluster leaving the pits, nothing while driving, and about 5 s extra on the run that builds the file
- [reflex-2026-09-12](research/reflex-2026-09-12.md), NVIDIA Reflex was added to a game that ships none, confirmed working by the driver itself, and measured across four two lap runs to make no difference to frame rate on the reference machine because that machine is GPU bound at its thermal limit
- [responsive-ui-rounds-2026-09-15](research/responsive-ui-rounds-2026-09-15.md), the UI lane's fix rounds of 2026-09-14 and 2026-09-15, seven probe laps from the first measured build to the shipped responsive UI, what each lap showed, the numbers before and after every fix, the probe's own stalls, and what page opens still cost
- [session-leak-census-2026-09-16](research/session-leak-census-2026-09-16.md), TODO-023's census run, seven identical Red Bull Ring visits with two full memory dumps, the game's live heap growing about 57 MB a visit without levelling off, named from the dumps and the exe as every session left whole in memory by a cycle, the game mode a local server connection owns holding that connection in a list of strong pointers, with the heap slack, the VRAM side flat and the mesh budget never reached
- [texture-streamer-camera-cuts-2026-09-14](research/texture-streamer-camera-cuts-2026-09-14.md), BUG-021's deep dive with no new run, a camera cut forces a texture streamer pass that loads for the new shot before it drops the old one, starts at most 128 loads and none while any other resource job is unfinished, then waits a full second, which is the car's blur and at 1024 MB three passes of scenery blur, with the shipped fixes changing none of it and a follow up pass as the correction
- [texture-streamer-flip-2026-09-13](research/texture-streamer-flip-2026-09-13.md), the tile churn is the texture streamer measuring detail against the mip it has loaded and reading the answer as if against the full texture, confirmed live, fixed from the mod behind an off by default switch, with the pool found full in normal play, 33.6 MB/s of repeat traffic while driving at the Red Bull Ring and 3.5 GB of repeated file reads a session
- [texture-streamer-overload-2026-09-13](research/texture-streamer-overload-2026-09-13.md), a census of every kick in a thirty car race shows the texture streamer ranking each texture by its least important request and loading only whole steps, both fixed from the mod and seen fixed in game, with what is left being a 1 GB pool that holds the player's car and driver at the top rank and ranks AI cars like trackside props, left that way on the owner's call
- [tile-pool-reshuffle-2026-09-12](research/tile-pool-reshuffle-2026-09-12.md), the first measurement of the parked tile churn, 22 MB/s and about 4 percent of frame time, with the probe and the dedupe built that day, several of whose conclusions the 2026-09-13 round overturned, the cause being the texture streamer's feedback flip and not the pool
- [ui-lag-deepdive-2026-09-14](research/ui-lag-deepdive-2026-09-14.md), BUG-014's deep dive with no new run, the menu and HUD lag split into five separate costs, the controls page freeze as navigation scans in script, interaction as one Cohtml task that grows with the page, the pit menu and its pages updated one frame in three, document loads with stylesheets parsed again and vehicle setup built twice, and a light HUD, with what the mod's newer capabilities reach, twelve ranked fixes and one decisive developer build
- [ui-lag-hunt-2026-09-06](research/ui-lag-hunt-2026-09-06.md), one morning of instrumented runs into the menu and settings page lag, every lever the DLL had was tried and measured, the engine's surface and the measurements, with several readings of where the cost sits corrected by the deep dive of 2026-09-14

## systems

- [content-package](systems/content-package.md), the content.kspkg layout, table of contents, hash and cipher, as read by tools/kspkg.py
- [directstorage-streaming](systems/directstorage-streaming.md), how the game streams through DirectStorage, how its texture streamer decides and how VRAM pools are sized
- [engine-flags](systems/engine-flags.md), the engine's gflags, which ones matter, and how the mod sets them
- [package-override-layer](systems/package-override-layer.md), how loose files under acevo_mods replace or add entries of content.kspkg at run time
- [responsive-ui](systems/responsive-ui.md), the responsive UI, the one switch that keeps the game's menus smooth and the HUD from uneven driving frame times, its parts, where each lives, what each patches and how it checks the build first, and the shared Cohtml hooks it and the UI probe stand on
- [session-leak-fix](systems/session-leak-fix.md), the switch that frees the practice and menu sessions the game keeps in memory for the rest of the process, the reference cycle it breaks, the one call it patches in the exe, its log lines and what it has been run on
- [settings-files](systems/settings-files.md), where the game keeps user data and how the binary settings files are structured
