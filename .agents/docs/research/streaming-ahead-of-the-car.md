---
name: streaming-ahead-of-the-car
kind: doc
description: the road and racing line data the game ships, where a predicted position could enter its streamers, and what that fixes, from the 2026-12-16 research
updated: 2026-12-16
links: [docs/systems/texture-streamer.md, docs/systems/directstorage-and-video-memory.md]
author: ecstra
editor: ecstra
---

# Streaming ahead of the car

From a research pass on 2026-12-16 that decoded the 0.10.1 road and track files, with no launch. A racing game knows where the car will be in the next seconds, and ACE ships everything needed to know it. The hard part is getting that into streamers that react to the camera and to what is on screen, while the texture pool is already full. So looking ahead cannot add room. It can choose what gets dropped, the textures behind the car, and ask for sharper textures about a second sooner. The likely wins are textures that sharpen late at speed and after camera cuts. Load hitches between free roam sections are not proven to exist yet.

## Seen in the files

- **The free roam road graph.** `content\tracks\eifel\traffic.roadcache` is 255 MB, holding 1,328 road centre lines that total 375 km and 24,368 lane and connection lines. Each has a point about every 0.9 m with distance, position, up and forward in world metres. The map spans about 21 by 26 km.
- **Circuit lines.** Every layout has an ideal line, a pit lane file and a track control points file, decoded for the Nürburgring GP layout. Eifel has no AI lines, and its scene logs 3,800 road splines at load.
- **Terrain quadrants.** Terrain is 230 tiles on a 17 by 16 grid. The exe logs `Loading quadrant Satview {} to tier {}` and `Dropping quadrant ...`. A free roam load logs 2,067 colliders beyond 1,200 m held back and streamed at run time, and terrain collision is streamed around cars.
- **Telemetry.** The exe writes the public shared memory pages `acevo_pmf_physics`, `acevo_pmf_graphics` and `acevo_pmf_static`. Community layouts give velocity, heading, track progress, the focused car and positions for up to 60 cars. That the 0.10.1 layout matches the community one is inferred.
- **The streamers.** The texture pass sits at RVA `0x216ada0`, `Streaming kick In`. There is a separate texture feedback pass with its own depth buffer, a `Camera Cut this frame` flag and a track renderer that works per world grid cell. `traffic_center_on_camera` is on by default. Nothing near any streamer string uses velocity or looks ahead, and only the traffic AI looks 70 m ahead.
- **Inferred, not checked.** The distance ranking measures from the camera, the feedback pass reuses the main view's draw list and quadrant tiers go by distance to the camera.

## Ranked

1. **Drop what is behind first.** Rank textures by distance to a point 1 to 1.5 s ahead on the road, or weight ahead over behind. NFS Most Wanted cuts the effective distance of sections ahead by up to 67 percent at 60 m/s and caps its lookahead at 1.5 s or 100 m. It is one patch in the texture pass, pinned to the build. On 0.9.1 feedback ranks of 25,000 to 40,000 beat every distance rank, as `docs/systems/texture-streamer.md` says, so this gains little unless demand behind the car is lowered too, which could blur the mirrors.
2. **Feedback from a camera ahead.** Draw the feedback for the frame the streamer reads from the camera moved ahead along the road. At 200 km/h the car covers 55 m between passes, so this targets late sharpening directly. It needs the pass's view data, and what lies around a corner is probably culled anyway. Unreal's extra streaming views and its streaming cells sorted by velocity are the same idea.
3. **Load the next shot before a camera cut.** A replay knows the future, and TV cameras sit in fixed zones. Forcing a streamer pass with the next shot's camera about 1 s before the cut helps replays and showcase shots. On 0.9.1 a livery took 1.2 to 2.3 s to sharpen after a cut. Unreal's Cinematic Prestreaming records page requests and plays them back before cuts, and GTA V has a similar request list.
4. **Free roam sections.** Move the loading centre for terrain quadrants, held back colliders and traffic spawns ahead along the road graph. The gain is unknown, since the baseline run had only 6 frames over 33 ms in 3 minutes.
5. **Many cars.** The 60 car positions let the mod favour cars closing in. The gain is small, since the player's car alone held 487 MB in a 0.9.1 race.
6. **Early DirectStorage reads to warm caches**, worth about nothing. On 0.9.1 the drive ran at 470 MB/s of its 3 GB/s during a load, a queue accepts only its declared source type, and the mod cannot place tiles itself.

## Angles the usual answers leave out

- **The best possible eviction.** Belady's rule drops whatever is used furthest in the future. On a known route that is computable, and on a circuit what is behind is needed again one lap later.
- **Learned per lap.** Record the requests against track progress on lap 1, then raise those textures 1 to 2 s early on later laps, the record and replay trick of GTA and Unreal, learned live.
- **Junctions.** Weight both branches using the road graph and the steering, where NFS used prediction zones placed by hand.

## Measuring

- **Blur at speed.** Log tile requests with track progress and speed from shared memory, and measure how long and how far a level waits from its first feedback request until it is resident.
- **Pop in.** Run with `-log_info=meshStreamer` beside a screen recording on a fixed route.
- **Section hitches.** Line up PresentMon frames over 33 ms with the proxy's request log and the quadrant and collider loads, after first proving the hitches exist.
- **Camera cuts.** A fixed replay clip, timed from the cut until the car's tiles land.
- **Many cars.** A 30 car start, counting cars within 20 m whose textures sit below the level asked for.
- **Runs vary.** Streaming traffic varies 28 percent between runs, so the feature switches on and off on alternate laps inside one session.

## Where evidence is thin

No public lookahead details turned up for Forza Horizon, which streams at 256 to 270 mph, The Crew, Burnout Paradise or Test Drive Unlimited. Spider-Man used about 800 tiles of 128 m and loaded about one tile a second at top speed. GTA's velocity input exists, but what it does is undocumented. Unreal's preroll before camera cuts is unreliable by forum reports.

## Sources

- NFS Most Wanted's decompiled track streamer, github.com/dbalatoni13/nfsmw
- Unreal's streaming sources, dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/FWorldPartitionStreamingSource and FStreamingSourceVelocity, and its secondary view location, docs.unrealengine.com/4.27/en-US/API/Runtime/Engine/IStreamingManager/FSlaveLocation/index.html
- Cinematic Prestreaming, forums.unrealengine.com/t/community-tutorial-cinematic-prestreaming-virtual-textures/2232467, and texture pop at camera cuts, forums.unrealengine.com/t/texture-pop-between-camera-cuts-using-sequencer/2663207
- GTA's focus with velocity, ragemp2wiki.pages.dev/streaming-setfocusposandvel, and its request lists, docs.rs/cfx/latest/cfx/client/streaming/index.html
- Insomniac on Spider-Man, blog.playstation.com/2018/09/06/insomniac-interview-the-tech-behind-marvels-spider-man
- Forza Horizon, ibtimes.co.uk/forza-horizon-ralph-fulton-interview-playground-360-386298, and The Crew 2, gamedeveloper.com/design/q-a-inside-the-tools-and-techniques-used-to-build-i-the-crew-2-i-s-open-world
- Prefetching along paths, Funkhouser 1992, cs.princeton.edu/courses/archive/spr01/cs598b/papers/funkhouser92.pdf, Corrêa 2003, sci.utah.edu/~csilva/papers/pvg2003.pdf, and CyberWalk, dro.dur.ac.uk/608/1/608.pdf
- The ACE shared memory layout, docs.rs/crate/kerb/0.1.1/source/src/ac_evo/structs.rs
- Belady 1966, IBM Systems Journal
