---
name: memory-index
kind: doc
description: index of project memory, one line per fact
updated: 2026-12-04
links: [INDEX.md]
---

# Memory Index

Project facts, one line each.
Built by the brain tool from the folder it lists.

- [check-the-install-before-asking-for-a-launch](check-the-install-before-asking-for-a-launch.md), build.ps1 builds into dist and only -Install copies it into the game, so the installed dstorage.dll is checked against dist before the owner is asked to launch
- [community-tools-assume-32mb-toc](community-tools-assume-32mb-toc.md), public kspkg tools read a 32 MB table of contents, 0.9.0 uses 64 MB
- [dstorage-dll-is-only-a-forwarder](dstorage-dll-is-only-a-forwarder.md), dstorage.dll only forwards to dstoragecore.dll, which holds the runtime and which the game claims by name at start-up, and nothing checks that the two versions match
- [feedback-public-docs-are-for-players](feedback-public-docs-are-for-players.md), the owner called the readme and the changelog AI slop on 2026-09-15, the public files are written for players in short plain lines and checked against public-docs before any change
- [feedback-review-only-when-asked](feedback-review-only-when-asked.md), a code review runs only when the owner names one, closing a branch does not imply it, and review findings are fixed without the hunter and verifier loop
- [feedback-ship-as-installable-mod](feedback-ship-as-installable-mod.md), the owner wants the result installable by anyone, not a one machine hack
- [free-roam-is-a-password-away](free-roam-is-a-password-away.md), 0.9.0 ships the Free Roam mode complete in code and gated by a plain text password plus a hidden menu panel, the content is the Nürburgring scene and stops at the complex
- [game-requests-1gb-staging-buffer](game-requests-1gb-staging-buffer.md), the game asks DirectStorage for a 1024 MB staging buffer and the runtime keeps two in VRAM
- [ghost-car-records-but-never-shows](ghost-car-records-but-never-shows.md), 0.9.0's ghostcar_enabled flag records every finished lap, saves the best as a .ghost file, loads it for the same car and layout and samples it every frame into a pose that nothing in the exe draws
- [handled-faults-stall-the-game](handled-faults-stall-the-game.md), the game's crash logger catches every access violation first, even one the mod's __try handles, and stalls that thread 120 to 210 ms writing a symbolised stack, so mod code must never probe memory by faulting
- [reference-machine-has-no-direct-gpu-display](reference-machine-has-no-direct-gpu-display.md), the reference machine presented through its integrated AMD GPU until 2026-10-16, when a USB-C to DisplayPort cable put the monitor on the NVIDIA GPU, so runs before that date went through a cross adapter copy and runs after it do not
- [release-build-ignores-gflags-cli](release-build-ignores-gflags-cli.md), the release build only parses a whitelist of single dash switches, not gflags syntax, and the whitelist includes the per logger log level switches
- [reported-working-configurations](reported-working-configurations.md), the machines players report the mod working on and where each report came from, Nvidia and Radeon and Linux through Proton, plus the open reports, most of the graphical ones now BUG-039, the shader cache the mod turns on, because the readme claims a list and nothing else in the repo recorded it
- [the-game-folder-ini-drifts-between-runs](the-game-folder-ini-drifts-between-runs.md), the acevo_perf.ini in the game folder holds whatever the last run needed, so it is diffed against the ini the run should have before every launch
- [thermal-throttle-dominates-lap-fps](thermal-throttle-dominates-lap-fps.md), the reference laptop's GPU throttles within two minutes of driving, the owner's undervolt held the clock flat for a day and hung the GPU, so it is off again and throttling is back
