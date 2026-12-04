---
name: todos-index
kind: doc
description: the work tracker's index, open items first
updated: 2026-12-04
links: [INDEX.md]
---

# Todos Index

Open items first, grouped by area. Done, dropped and refiled are
summarized by area with counts.
Built by the brain tool from the folder it lists.

## Open

### engine-flags

- [TODO-016](TODO-016-run-the-four-untouched-in-game-engine-flags.md), four of the 178 never run engine flags bear on frame rate and the 1 percent lows, and all four are reachable from the ini today with no build, so measure them from a fixed stationary view before spending effort on anything expensive

### foundation

- [TODO-032](TODO-032-adapt-the-mod-to-game-version-0-10.md), when the game's 0.10 arrives with free roam, check every part of the mod against the new build, since every byte patch and vtable read is tied to 0.9.1's stamp and will stand down on 0.10 until it is read again, and see which UI fixes the developers' own work may have made redundant

### release

- [TODO-020](TODO-020-cut-0-3-2-after-the-three-open-investigations.md), 0.3.2 is not cut until the streaming layer, the 1 percent lows and the VRAM overhead have each had their round, because the release is meant to be final rather than a staging post

### render

- [TODO-010](TODO-010-resume-the-one-percent-low-hunt.md), pick the 1 percent low hunt back up from the recorded evidence, now through the deep dive of 2026-09-14, whose two runs replace the leads never tested and the instruments that were removed
- [TODO-017](TODO-017-tier-2-variable-rate-shading.md), the engine already asks for MAX combining against a screen space shading rate image and only ever arms it for VR, so binding an image of our own is two vtable hooks, measured as a constant image first to price the ceiling before building an edge aware one
- [TODO-022](TODO-022-frame-time-with-and-without-the-mod.md), the owner reads about 10 ms frame time without the mod against about 13 ms with it, and wants to know whether something is wrong, which needs a controlled comparison that separates the mod's deliberate texture pool from anything that costs frames for nothing
- [TODO-031](TODO-031-reproduce-the-pso-cache-glitches-at-medium-textures.md), try to see BUG-039 on the reference machine with the cache on and warm and texture quality at Medium, the setting one player saw it at on every launch, because a fix that keeps the cache's few seconds per load can only be built against a glitch that shows here

### streaming

- [TODO-009](TODO-009-overlay-serves-copies-so-loose-files-stay-editable.md), the override layer keeps every requested loose file open for the life of the game, so a modder cannot edit it until the game exits
- [TODO-013](TODO-013-faster-session-loads.md), cut the session load, 17 s on the Nurburgring with three quarters of it in one streaming phase that issues tens of thousands of 30 KB requests at a fifth of the drive's speed, by reading ahead in the proxy and serving those requests from memory
- [TODO-014](TODO-014-proxy-implements-enqueuerequests-if-the-game-asks.md), implement IDStorageQueue3 in the queue proxy if a future game build ever asks for it, because today the proxy declines it to keep the overlay and the statistics in the path
- [TODO-019](TODO-019-tile-upload-dedupe-done-properly.md), the round for the redundant tile traffic that is left, since the parked churn is now fixed at its source, which is driving, 97 percent of 20 GB in ten minutes at the Red Bull Ring asking again for mips already requested, with the 2026-09-12 dedupe's cliff shown impossible and its real wrong texture defects named
- [TODO-021](TODO-021-the-engine-reads-the-same-data-twice.md), the engine reads 3.5 GB of package data a second time in one session, 633 MB of it inside a single Nürburgring load, the same with the mod passive, and the owner counts that as wasted operation rather than load time
- [TODO-024](TODO-024-a-follow-up-streamer-pass-after-a-camera-cut.md), build and test a follow up texture streamer pass after a camera cut whose own pass could not load, fired the first frame the Resource Manager's job count reads zero, behind an every other cut arm so one Red Bull Ring pit menu run carries its own control

### tooling

- [TODO-026](TODO-026-one-lean-etw-trace-of-the-slow-frames.md), one Windows performance trace of a parked minute and a lap, started by the owner from an elevated prompt, to name what the present thread waits on and who wakes it in BUG-009's slowest frames, its game code by RVA and the 60 Hz beat, replacing every in process instrument the hunt used to bring back

## Closed

- engine-flags: 0 done, 1 dropped
- release: 2 done, 0 dropped
- render: 3 done, 0 dropped
- stability: 1 done, 2 dropped
- streaming: 5 done, 0 dropped
- tooling: 1 done, 0 dropped
- ui: 1 done, 1 dropped
