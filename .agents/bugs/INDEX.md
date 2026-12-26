---
name: bugs-index
kind: doc
description: the defect tracker's index, open bugs first
updated: 2026-12-26
links: [INDEX.md]
---

# Bugs Index

Open bugs first, grouped by severity. Fixed, wontfix and refiled below.
Built by the brain tool from the folder it lists.

## Open

### breaks

- [BUG-039](BUG-039-the-owner-s-pc-went-down-as-the-game-started.md), on 2026-12-26 at 14:53 the whole machine went down some 3 s after the game's process started, before any code of the mod had run, and Windows kept no crash code

### bug

- [BUG-002](BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md), other cars and the ground under the grass stay blurry in free roam while video memory sits unused, with the fixed 1 GB tile pool full
- [BUG-003](BUG-003-free-roam-runs-slow-on-the-first-visit-after-a-race.md), free roam right after a race ran 30 to 40 fps, and the next visit through the menu ran 60 to 70, with memory and pools the same in both
- [BUG-004](BUG-004-the-terrain-shows-through-the-road-in-free-roam.md), patches of blurry ground show over the road surface in free roam, with stepped edges, at the 21:14 roundabout
- [BUG-007](BUG-007-dark-smudges-surround-things-in-front-of-a-wall.md), in free roam a soft dark veil surrounds vents, pillars, sign posts and the wiper, with and without the mod's changes
- [BUG-008](BUG-008-textures-sharpen-late-and-shift-sideways-in-free-roam.md), shading and textures become clear only when near, and shift a little to the left or right as they do, with and without the mod's changes
- [BUG-009](BUG-009-the-free-roam-map-stutters-and-flashes-when-the-car-starts-moving.md), the small map on the driving screen in free roam stutters and flashes black or grey two or three times as the car moves off from a stop, with and without the mod's changes
- [BUG-010](BUG-010-the-game-does-not-answer-windows-for-half-a-minute-at-every-start.md), the window stays white for 25 to 33 s at launch while the game prepares 575 pipelines on the thread that answers Windows, so a click brings up the not responding box, with and without the mod's changes
- [BUG-012](BUG-012-the-world-map-and-the-small-map-stop-loading-in-free-roam.md), after some driving the full map shows only the part loaded before and the small map shows its marks with no map under them, however long the player waits
- [BUG-014](BUG-014-a-replay-slows-down-as-the-crowd-comes-into-view.md), at the Red Bull Ring a replay fell from about 90 fps to 34 while the people at the start were in view, all of it graphics card time in the depth and the main pass
- [BUG-016](BUG-016-the-game-ends-with-ran-out-of-jobs-when-a-replay-is-jumped-about-in-too-fast.md), each jump in a free roam replay queues thousands of loads, and jumps quicker than they are done fill the game's fixed list of jobs, which ends the game, with and without the mod's fixes
- [BUG-017](BUG-017-things-show-in-the-wrong-place-and-shape-after-a-jump-then-pop-right.md), in a free roam replay the ground, the road and the buildings first show in the wrong place or shape, though sharp, and then pop to where they belong
- [BUG-018](BUG-018-cars-stand-under-the-ground-in-free-roam.md), through a hole where the ground had not loaded the owner saw several cars standing below it, on the Eifel map near the start of the replay
- [BUG-019](BUG-019-the-ground-is-drawn-with-another-object-s-texture-number-for-a-moment.md), right after a jump the ground's shader read a small texture that was never the ground's and had been deleted, which no longer crashes the card and may show as a black or wrong patch
- [BUG-020](BUG-020-the-road-behind-the-car-shows-a-grainy-trail-in-the-chase-view.md), from behind the car the road it just drove over is grainy and sharp in the shape of a fan, while the road around it is smooth, with and without the mod's fixes
- [BUG-023](BUG-023-signs-and-posters-get-sharp-one-to-two-seconds-late-at-speed.md), the game looks once a second at which textures are in view, so at highway speed a sign is passed before it is sharp, and it goes back to blurry within two seconds of leaving the view
- [BUG-024](BUG-024-things-pop-up-where-one-section-of-the-map-meets-the-next.md), driving through free roam the owner sees things pop up at random at the edges of each section of the map
- [BUG-025](BUG-025-a-see-through-green-shape-stands-over-a-parked-car-at-a-petrol-station.md), in free roam a bright green see through box with wheels stands around a parked car at the petrol station with the yellow sign, in every run with and without the fixes
- [BUG-028](BUG-028-cars-and-houses-flash-in-other-places-more-often-after-a-graphics-change-and-at-low-frame-rates.md), things in free roam jump to another place for a moment and back, far more often after any graphics change until the game is quit, and more the lower the frame rate
- [BUG-029](BUG-029-light-falls-on-the-driver-s-glove-in-flat-triangles.md), from the driver's seat the light on the driver's glove and sleeve breaks into flat triangles, with and without the rule for the car's hidden detail
- [BUG-030](BUG-030-people-far-away-stand-still-and-jump-into-place-as-one-comes-closer.md), spectators on the bridge at the Ringwerk stand frozen from afar, then stand elsewhere and move once the car is near, in versions before and after the shared memory alike
- [BUG-031](BUG-031-houses-jump-to-a-finer-detail-with-no-blending-as-one-comes-closer.md), 23 house models swap all their walls and roof for one painted picture at 36 to 64 m, which changes nearly the whole house in one frame, and other parts of houses swap their model at 9 to 273 m with smaller changes, and the game blends none of it
- [BUG-032](BUG-032-light-and-shadow-on-trees-and-houses-change-in-steps-as-one-comes-closer.md), far trees are flat pictures with a material of their own that turn into real trees at 317 to 636 m, and the sun's shadows come in three zones that end at 65, 179 and 650 m, so the shading changes several times on the way in
- [BUG-033](BUG-033-knocked-over-things-fall-through-the-ground.md), in free roam banners and tufts of grass that the car knocks loose fall through the ground instead of lying on it
- [BUG-034](BUG-034-the-picture-halts-for-a-moment-while-driving.md), while driving in free roam a frame takes 25 to 67 ms where 15 is usual, some 20 times a minute, since the game's own thread gives back card memory, waits for the driver or waits for its other threads
- [BUG-035](BUG-035-the-graphics-driver-stands-still-for-a-second-and-a-half-once-in-a-while.md), twice so far nine frames in a row took 94 to 268 ms with the card idle and every call into its driver taking some 75 ms, with and without the mod's fades, and what does it is not known
- [BUG-037](BUG-037-distant-trees-look-washed-out.md), the owner sees far trees with a pale, whitish blur over them, which is not looked into yet
- [BUG-038](BUG-038-the-card-waits-longer-for-the-processor-in-a-drive-than-it-did-a-day-ago.md), a drive on 2026-12-26 ran 1 ms a frame slower than two of the day before at the same places, the card did 1 ms less work and stood idle 1 ms more, and what the processor does more is not known
- [BUG-041](BUG-041-once-in-some-minutes-of-driving-a-frame-waits-thirty-milliseconds-for-nobody-known.md), three single frames of 41 to 49 ms in seven minutes of driving on 2026-12-26 stood for 28.7 to 33.6 ms in three different places, with nothing loading beside them, and what they waited for is not known
- [BUG-043](BUG-043-the-logos-of-the-car-makers-take-three-to-four-seconds-to-show-in-a-garage.md), opening the vehicle picker in a garage of free roam shows the makers' logos three to four seconds late, since they wait for room in a texture pool that is full
- [BUG-044](BUG-044-the-makers-logos-sometimes-stay-in-texture-memory-after-the-garage.md), after a visit to the vehicle picker some 134 MB of car makers' logos can stay with the menu's engine for the rest of the drive, so the world has that much less for its textures
- [BUG-046](BUG-046-each-pause-and-each-way-back-to-the-drive-freezes-the-picture-for-a-moment.md), pausing or resuming in free roam makes one frame of 150 to 180 ms and two to four of 60 to 95, since the game's own thread waits until the menu's engine has built the whole page anew

### nit

- [BUG-013](BUG-013-some-traffic-cars-slide-with-still-wheels-and-vanish-after-a-crash.md), in free roam some of the traffic slides along with wheels that do not turn, sunk into the ground to the rims, and a traffic car that crashed is gone after a while
- [BUG-036](BUG-036-a-house-in-n-rburg-turns-from-dark-to-lit-in-one-frame.md), house_1_13 is nearly black beyond 218 m and lit within it, as the game's file has only zeros for the second set of texture places in its last step
- [BUG-040](BUG-040-half-a-second-at-half-the-frame-rate-after-each-change-of-the-camera.md), each time the camera changes in free roam, on foot, back in the car or in a pause, the card draws the clouds whole for 32 frames, 11 to 12 ms more in each, so 72 fps fall to some 40 for half a second
- [BUG-045](BUG-045-the-video-on-the-big-screens-beside-the-road-is-blurry.md), the picture on the trackside screens is coarse blocks from near by, since the game's own file holds 64 pictures of 256 by 256 on one sheet

## Fixed

- [BUG-001](BUG-001-the-game-hangs-after-free-roam-with-its-resource-manager-spinning.md), leaving free roam, the game thread waits for a terrain task that waits for a pool slot only a new frame frees, so the window stops responding, on plain 0.10.1 too
- [BUG-005](BUG-005-planted-bug-test-output-is-committed-and-names-the-user.md), cargo mutants output was committed to 0.5 and pushed, and its debug log names the Windows user in file paths
- [BUG-006](BUG-006-the-graphics-card-hangs-when-the-game-leaves-fullscreen-at-a-lower-resolution.md), the graphics card hung when the game put the desktop's resolution back after 1280x720 fullscreen, since the mod's pool fix had freed the old renderer early, and no longer does once the fix frees nothing
- [BUG-011](BUG-011-a-car-reset-in-free-roam-can-leave-the-loading-screen-up-for-good.md), after a reset of the car the loading screen kept drawing for minutes while the loading threads span on a full texture pool, and the hang fix did not step in since the picture never froze
- [BUG-015](BUG-015-the-graphics-card-faults-while-the-game-drops-a-lot-at-once-and-the-game-ends.md), the graphics card faulted as the game jumped or let go of a lot, since the ground was drawn with a texture deleted over a second before, and the mod now empties a deleted texture's entry
- [BUG-021](BUG-021-the-old-tarmac-car-parks-in-free-roam-stay-blurry.md), the ground's old tarmac beside the Ringwerk shows as a smooth blur close to the car, the same with and without the mod's fixes, though its texture is 4,096 texels wide
- [BUG-022](BUG-022-the-car-selection-page-keeps-280-mb-of-texture-memory-for-the-rest-of-the-session.md), opening the car selection page before free roam put about 4,400 tiles of 64 KB into the texture tile pool, held by textures the streamer does not look after, and they stayed until the game quit
- [BUG-026](BUG-026-the-ground-is-gone-in-places-after-a-graphics-change-remakes-the-texture-pool.md), a graphics change in free roam that makes the game rebuild its texture pool clears the blocks of ground the mod brought in, and the mod does not bring them in again
- [BUG-027](BUG-027-textures-and-models-keep-less-memory-after-going-to-a-much-larger-picture-and-back.md), after supersampling at 200 percent and back in free roam both budgets came out a fifth smaller for the rest of the session, since the larger renderer was taken for part of the world
- [BUG-042](BUG-042-the-vehicle-picker-in-a-free-roam-garage-keeps-283-mb-of-the-texture-pool-until-the-game-is-quit.md), opening the vehicle picker in a garage of free roam leaves the world 680 MB of textures in place of some 958 for the rest of the drive, since the game and the mod let go of the car pictures only before a world loads
