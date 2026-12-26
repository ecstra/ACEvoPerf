---
name: build-specs-index
kind: doc
description: index of the build specs, one per branch, open first
updated: 2026-12-26
links: [INDEX.md]
---

# Build Specs Index

One build spec per branch, what it builds and how it proves it, open first.
Built by the brain tool from the folder it lists.

## Draft

- [BUILD-026](BUILD-026-roads-keep-their-detail-when-the-models-memory-is-full.md), road pieces always get the detail the view asks for, and every model placed on its own is measured from where it stands, so the ground no longer comes up through the road
- [BUILD-028](BUILD-028-the-texture-pool-takes-what-the-card-has-left.md), textures get the video memory that lies free, worked out for each card at startup and at a graphics change, in place of two fifths of a remainder and at most 1,433 MB
- [BUILD-032](BUILD-032-the-texture-pool-is-made-of-blocks-and-takes-what-the-card-has-left.md), the texture pool as blocks of 64 MB in which the mod picks each tile's place, moved aside while a graphics change builds the new renderer, so it can be some 500 MB larger without the slow frames of the last try

## Acked

- [BUILD-052](BUILD-052-hidden-triangles-are-left-out-with-msaa-in-vr-and-on-several-screens.md), the fix with the largest gain in fps rests with MSAA, in VR, on triple screens and in passes with few draws, so it is taught each view of a picture, several samples a pixel and both eyes in one pass

## Closed

- [BUILD-001](BUILD-001-foundation.md), Agent Setup as a project, the rules, slim docs and an empty Rust workspace with green gates
- [BUILD-002](BUILD-002-pass-through-proxy.md), the entry crate's dstorage.dll hands every DirectStorage call to the game's own runtime and logs what it found
- [BUILD-003](BUILD-003-memory-diagnostics.md), a development build samples the game's video memory and the process's memory four times a second, lined up with PresentMon
- [BUILD-004](BUILD-004-exception-diagnostics.md), a development build logs every exception in the game's process with its type, thread and throw site, to name what leaves the scheduler's lock taken
- [BUILD-005](BUILD-005-cancel-a-tile-wait-once-the-game-has-stopped.md), a texture load stuck waiting on the full tile pool is cancelled through the game's own cancel path once frames have stopped for 10 s and the window reads as hung, ending the hang after free roam
- [BUILD-006](BUILD-006-tile-pool-diagnostics-and-a-size-experiment.md), a development build logs how full the texture tile pool runs while driving, and an experiment build makes it 1280 MB, to show whether a bigger pool clears the blur
- [BUILD-007](BUILD-007-the-tools-as-a-rust-crate.md), the package reader, the settings tool, the exe analysis, the frame time analysis and the hang reading become commands of a Rust program that never ships
- [BUILD-008](BUILD-008-the-planted-bug-test-output-leaves-git.md), the committed cargo mutants output leaves the repository and git ignores it from now on
- [BUILD-009](BUILD-009-one-structured-log-for-players-and-a-session-folder-for-development.md), every log line names its level and feature, a header and an exit summary say what ran, the last log is kept, and development files leave the game folder
- [BUILD-010](BUILD-010-time-each-render-step-on-the-gpu-in-the-development-build.md), a development build times each command list the game submits on the GPU, names it, writes it beside PresentMon's frames, and acevo-tools prints each step's cost per frame
- [BUILD-011](BUILD-011-tell-the-player-once-when-the-game-version-is-unsupported.md), on a game version the mod does not know, one message box tells the player once that ACEvoPerf is off and the game runs normally, with the releases page
- [BUILD-012](BUILD-012-the-steps-command-reads-chunks-and-copies-by-step.md), acevo-tools steps counts each drawcallChunk list toward the step before it and merges each step's two copies, so a launch reads straight off by step
- [BUILD-013](BUILD-013-bring-the-mod-s-patches-to-0-10-2.md), the hang guard, the pool capture and the exit summary work on 0.10.2+release.122 again, through a table of patch spots per game build
- [BUILD-014](BUILD-014-keep-the-texture-pool-through-a-graphics-change.md), a graphics change no longer halves the texture pool and the mesh budget, since the old renderer's memory is really freed before the game counts, and the loaded world is not paid for twice
- [BUILD-015](BUILD-015-give-back-the-video-memory-directstorage-keeps-for-decompression.md), about 260 MB of video memory DirectStorage holds for decompressing on the GPU, which the game never does, goes to its textures and meshes instead
- [BUILD-016](BUILD-016-our-own-culling-shader-stops-drawing-hidden-objects.md), cars, houses, trees and props hidden behind something are no longer drawn, through a culling shader of our own in place of the game's, with margins that keep anything from popping at speed
- [BUILD-017](BUILD-017-hidden-ground-is-no-longer-drawn.md), the free roam ground gets its real heights from the game's own files, so the game stops drawing ground nobody sees, in every view
- [BUILD-018](BUILD-018-keep-the-texture-pool-without-freeing-the-old-renderer-early.md), the pool fix no longer has the game free its old renderer before the new one is built, and only corrects the game's count, so the pools keep their size and the graphics card no longer hangs when the monitor's resolution is put back
- [BUILD-019](BUILD-019-a-bench-that-plays-captured-frames-with-and-without-our-shaders.md), one command turns a PIX capture into a program, plays it with the game's shaders and with ours, and lists every picture that changed and the time each took, with no launch of the game
- [BUILD-020](BUILD-020-the-ground-asks-for-room-before-it-loads-so-the-texture-pool-no-longer-jams.md), the free roam ground loads its finest heights only once the texture streamer has made room for them, and a load that waits on a full pool for long gives up, so no loading screen or drive hangs on it
- [BUILD-021](BUILD-021-load-only-the-ground-near-the-car-so-the-texture-pool-has-room-for-sharp-textures.md), the two finest levels of the free roam ground come in by blocks of 64 KB around the car, about 8 MB in place of 127, and the pool gets the rest back for other textures
- [BUILD-022](BUILD-022-a-testbench-that-plays-the-same-drive-back-in-the-game-free-roam-too.md), the test build saves a free roam drive as one of the game's own replays, plays it for the old and the new mod and compares speed, memory and pictures at the same moments
- [BUILD-023](BUILD-023-a-deleted-texture-leaves-an-empty-entry-behind-so-the-graphics-card-no-longer-crashes.md), the mod empties a texture's entry in the card's list as the game takes its number back, so a stale number reads black in place of a crash, and a development build finds who holds the stale number
- [BUILD-024](BUILD-024-two-passes-of-the-same-replay-compared-for-speed-memory-and-picture.md), the test build notes where each frame of a replay stands and keeps pictures of it, and a tool lines two passes up and says what got slower and which pictures changed
- [BUILD-025](BUILD-025-textures-on-the-screen-get-their-room-first.md), the texture streamer serves what the graphics card shows before anything else and promises only the room there is, so ground, signs and cars near the player come in sharp without more memory
- [BUILD-027](BUILD-027-small-model-pieces-share-their-memory.md), the vertex and index buffers of models up to 256 KB share blocks of 4 MB instead of taking 64 KB slots of their own, which gives back about 240 MB on every card
- [BUILD-029](BUILD-029-detail-of-the-player-s-car-that-nobody-sees-gives-its-room-to-the-world.md), the driver's clothes, the dirt and damage maps and the cloth patterns of the player's car stay at 1,024 texels until everything else has its detail, which frees about 190 MB of the texture pool
- [BUILD-030](BUILD-030-pictures-of-the-menu-leave-the-texture-pool-once-the-drive-begins.md), the game empties its store of 278 car pictures before a race and forgets it before free roam, so the mod has it do so before every world loads and gives 278 MB back
- [BUILD-031](BUILD-031-people-and-other-models-that-bend-share-their-memory.md), people, birds and drivers take 458 MB in free roam where 300 would do, since each of their 4,100 small buffers takes a slot of 64 KB, a skeleton of five bones too
- [BUILD-033](BUILD-033-textures-load-while-a-few-other-loads-are-open.md), the game loads no texture for a whole second where any other loading job is open, which holds up more than half of the blurry pixels that have their room, and a few open jobs no longer do that
- [BUILD-034](BUILD-034-test-builds-write-down-where-things-are-drawn-to-find-what-jumps.md), a recorder in development builds alone that follows the place of every car, person and house as the game hands it to the card, to tell whether the game writes a wrong place or the card reads one too late
- [BUILD-035](BUILD-035-cars-and-the-world-stand-where-they-are-at-the-frame-s-own-moment.md), the camera and all cars are shown between two physics steps instead of on one, at the frame's own moment, so the world stops shaking by up to 3 ms of movement
- [BUILD-036](BUILD-036-a-traffic-car-that-comes-near-again-stands-on-the-ground-it-is-on.md), the game sets a traffic car that comes within 50 m again on the ground of its last visit for one frame, and the mod has it wait for the new answer
- [BUILD-037](BUILD-037-test-builds-write-down-what-the-game-does-in-a-long-frame.md), a recorder in development builds alone that keeps what the game's own thread was busy with whenever a frame takes far longer than its neighbours, to name what makes the world snap at the same places
- [BUILD-038](BUILD-038-the-world-keeps-moving-while-the-physics-stalls.md), where the physics stands still for a moment, the player's car and the camera go on by their own speed to the frame's moment, so the world no longer halts for one picture and leaps in the next
- [BUILD-039](BUILD-039-the-game-cleans-up-without-holding-a-frame-or-the-physics.md), old textures and buffers go back to the card a few at a time, solid shapes the physics is done with are deleted on a thread of the mod's own, and test builds name who holds the driver's lock and which jobs come late
- [BUILD-040](BUILD-040-a-loading-texture-no-longer-holds-the-driver-up-for-a-frame.md), the game's loading threads hand a texture's tiles to the graphics driver a small part at a time, so the frame gets its turn in between, and test builds write down how long each takes
- [BUILD-043](BUILD-043-only-triangles-that-can-show-go-through-the-main-drawing-step.md), a check on the graphics card between the depth pass and the main pass that leaves out every triangle this frame's own depth hides, so trees, grass and houses cost only what is seen of them
- [BUILD-044](BUILD-044-the-depth-step-draws-only-what-may-show-in-two-looks.md), before the depth pass the card guesses from the frame before which triangles show, draws those, looks again at the rest against that depth and draws what came into view, so nothing is missing and the forest loses another 2 to 3 ms
- [BUILD-045](BUILD-045-the-first-look-goes-by-what-showed-and-tests-nothing.md), the check of single triangles remembers on the card which triangles showed in the frame before, so its first look no longer reads a corner and the check costs a third less
- [BUILD-047](BUILD-047-the-game-s-own-thread-no-longer-caps-a-drive.md), more threads share the drawing, the physics sleeps while it waits, and a test build times every step of the game's thread in every frame, so a slow drive explains itself
- [BUILD-048](BUILD-048-the-world-is-ready-sooner.md), the game's own thread waits 2.5 to 3 ms a frame before it hands out the passes, so a test build times every job of every helper thread first, and the one that ends last is made shorter or starts sooner
- [BUILD-049](BUILD-049-less-work-for-the-card-that-nobody-sees.md), in the view from behind the car the card draws the world behind it 60 times a second for mirrors of 25 by 13 pixels, 0.9 ms of each frame, so they are drawn 20 times a second there, by the game's own plan and with its own smoothing
- [BUILD-050](BUILD-050-the-garage-s-car-pictures-go-as-the-drive-begins.md), the vehicle picker in a garage of free roam leaves 283 MB of car pictures in the texture pool, so the game empties its store of them as it opens the driving screen too, with its own function and in its own main loop

## Dropped

- [BUILD-041](BUILD-041-a-house-fades-into-its-far-picture-instead-of-swapping-in-one-frame.md), everything solid that stands around a track fades between the steps of its detail and where it appears, as trees do, so nothing of it changes in one frame
- [BUILD-042](BUILD-042-every-change-of-detail-takes-the-same-half-second-for-everything-the-game-draws.md), one fade by time in the two places where the game picks what version of a thing it draws, in place of a rule for each kind of model
- [BUILD-046](BUILD-046-the-ground-is-drawn-coarser-where-its-picture-is-small.md), mirrors, shadows, reflections and the texture step get the whole ground at full detail, 1.3 to 1.5 million triangles for a few thousand pixels in the mirrors alone, so the mod gives these passes a coarser grid of the same tiles
- [BUILD-051](BUILD-051-the-sun-s-shadows-of-still-things-are-kept.md), the game draws the shadows of roads, houses and plants anew in every frame, 1.0 to 1.3 ms of the card, so the mod keeps them for three to six frames and draws only what moves in each, which the lab gave back bit for bit
