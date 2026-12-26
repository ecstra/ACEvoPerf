---
name: todos-index
kind: doc
description: the work tracker's index, open items first
updated: 2026-12-26
links: [INDEX.md]
---

# Todos Index

Open items first, grouped by area. Done, dropped and refiled are
summarized by area with counts.
Built by the brain tool from the folder it lists.

## Open

### foundation

- [TODO-019](TODO-019-every-fix-says-what-kind-it-is-and-how-to-tell-that-the-game-no-longer-needs-it.md), each part of the mod is sorted into repairs of the game, video memory, quality of life or a faster part of our own, with the check that shows Kunos fixed it, so it can be taken out or adapted cleanly

### loading

- [TODO-012](TODO-012-find-what-the-free-roam-load-does-in-its-two-longest-blocks.md), the physics scene and the world setup hold the game's thread for about 10 of the 28.8 s of a free roam load, and nobody has looked inside

### memory

- [TODO-021](TODO-021-choose-what-windows-moves-off-the-graphics-card-first-when-memory-runs-short.md), where another program takes video memory while the game runs, Windows moves some of the game's off the card, and nothing says what should go last
- [TODO-023](TODO-023-find-out-whether-the-texture-pool-can-be-made-of-many-blocks-that-make-room-and-take-it-back.md), the texture pool as many blocks of 64 MB behind the game's own tile numbers could give some back for a graphics change or another program without loading everything again

### performance

- [TODO-034](TODO-034-the-physics-waits-asleep-instead-of-in-a-loop.md), in a drive the physics' thread takes 99 percent of a core, since it asks for the time without a rest until its next step is due, which heats the laptop and holds the card's clock down

### release

- [TODO-004](TODO-004-the-0-5-readme.md), the readme rewritten for 0.10 and 0.5, in the agreed outline, written at the release from what is proven
- [TODO-016](TODO-016-no-built-file-carries-the-builder-s-user-name.md), the DLL holds paths of the Rust toolchain in the builder's own folder, 31 times in the player build of 8d3f333, and a release must carry none
- [TODO-018](TODO-018-a-test-round-on-other-cards-before-the-release.md), every fix is tried by players on NVIDIA, AMD and Intel cards from 6 to 24 GB and above 1080p before anyone else gets it, since the reference laptop is one card at one size
- [TODO-020](TODO-020-everything-a-player-sees-is-ready-before-the-release-of-0-5.md), a proper changelog, a better readme, the Overtake page, a GitHub page, a trailer, a before and after comparison and tags that say what was tested on which card, all done before 0.5 goes out
- [TODO-028](TODO-028-clear-the-project-s-folders-down-to-what-is-needed.md), once the project is done, recordings, captures, builds and scratch files go, and only what a release or a doc needs stays

### render

- [TODO-015](TODO-015-see-whether-buildings-in-free-roam-are-drawn-as-doubled-shells.md), the owner saw the shell of a building behind the building while it loaded, and a hidden second shell drawn every frame would be work saved for the stable 80 fps
- [TODO-017](TODO-017-what-the-game-makes-and-deletes-about-30-times-a-frame-while-driving.md), while driving in free roam the game gives back some 2,200 texture and buffer numbers a second, about 30 a frame, and whatever it makes and deletes each time costs the processor time that the stable 80 fps needs
- [TODO-025](TODO-025-quality-of-life-fixes-kept-for-later.md), small faults of the game itself that cost no frames and that the owner wants fixed once the frame rate and the world are done
- [TODO-029](TODO-029-the-check-of-single-triangles-with-msaa-a-headset-and-large-models.md), the check that leaves hidden triangles out of the main drawing step rests for players with MSAA or a headset, and for models with more than 65,535 corners, so they win nothing from it
- [TODO-030](TODO-030-the-check-of-single-triangles-for-cars-that-drive-things-that-stand-once-and-the-ground.md), the check that leaves hidden triangles out takes only things drawn in many places, so the cars that drive, single houses and the ground still go to the card whole
- [TODO-031](TODO-031-what-the-processor-does-while-it-waits-and-the-heat-it-makes-for-the-card.md), in more than half of a drive the owner's card is held back by heat and loses 6 to 8 percent of its clock, so processor work that wins nothing costs frames too
- [TODO-032](TODO-032-lighter-trees-for-the-sun-s-shadows.md), the sun's shadows draw up to 1.2 million triangles of trees into a picture of 1,024 by 1,024, so a form with fewer and larger leaves would save about half a millisecond in the forests
- [TODO-033](TODO-033-more-of-the-game-s-own-threads-draw.md), the game gives drawing 5 threads of 16 and each waits 61 percent of the time, while its main thread is busy for all of the frame and caps a drive at some 70 fps

### stability

- [TODO-024](TODO-024-test-online-free-roam-and-races.md), players report low fps, stutters and other faults in multiplayer free roam, and none of the mod's fixes has been tried online or in a race

### tooling

- [TODO-009](TODO-009-acevo-tools-finds-a-new-build-s-patch-spots-by-their-anchors.md), a port command that finds each patch spot again in a new game exe from its bytes and neighbours and prints the new build's table for review, as 0.10.2 was ported by hand
- [TODO-010](TODO-010-measure-a-full-grid-and-an-online-session.md), every measurement so far is from driving alone, so nobody knows whether the CPU, the GPU or loading holds back a race with many cars
- [TODO-011](TODO-011-check-what-nvidia-s-game-filters-and-reflex-boost-cost.md), the filter DLL runs in nearly every logged session and the owner plays on Reflex On with Boost, and either may slow the game or heat the laptop
- [TODO-013](TODO-013-a-bench-that-plays-the-same-run-with-and-without-the-mod.md), one recorded run played with the old and the new build, so speed and picture are compared at the same places and a flash or a wrong material is caught before a player sees it
- [TODO-022](TODO-022-measure-what-the-test-version-s-recorders-cost-in-frame-rate.md), every drive so far was recorded with the development build, and nobody knows how many frames its recorders take from it
- [TODO-026](TODO-026-the-recorder-of-the-game-s-threads-follows-calls-without-trusting-what-it-reads.md), the development build's look at the game's threads ended the game once and is off unless asked for, until it walks a stack by reads that cannot fault

## Closed

- foundation: 1 done, 0 dropped
- logging: 1 done, 0 dropped
- project: 1 done, 0 dropped
- render: 1 done, 0 dropped
- stability: 1 done, 0 dropped
- tooling: 4 done, 0 dropped
