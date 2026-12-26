---
name: measuring
kind: doc
description: how to record a run with the development build and PresentMon so frame times and memory line up
updated: 2026-12-26
links: []
author: ecstra
editor: ecstra
---

# Measuring

How to record a run with the development build and PresentMon, so frame times and memory can be read side by side.

## The development build

- `cargo build -p acevo-dstorage --release --locked --features diag` builds `target/release/dstorage.dll` with the diagnostics in it. A player build leaves `--features diag` out and carries none of them.
- With the game closed, the game's own `dstorage.dll` is copied aside once, into `logs/stock-dstorage/`, and the development DLL is copied over it. Copying the stock file back undoes it.
- In the game folder it writes only the log, as a player build does. How the log reads is in the game logs doc.
- Its other files go into a folder of its own for each launch, `%LOCALAPPDATA%\ACEvoPerf\sessions\<YYYYmmdd-HHMMSS>\`, with `-1`, `-2` and so on after the name where two launches fall in one second. The folder holds a copy of `acevo_perf.log` that takes every later line too, `acevo_diag.csv`, `acevo_pools.csv`, `gpu_steps.csv` and `exceptions.log`. A `[diag]` line in the log names the folder.
- Where `LOCALAPPDATA` is not set or the folder cannot be made, a line in the log says so and those files are not written. The game folder stays clean either way.
- Under Proton the folder sits in the game's prefix, under `<Steam library>/steamapps/compatdata/3058630/pfx/drive_c/users/steamuser/AppData/Local/ACEvoPerf/`, going by Proton's usual layout. Not checked on a Linux machine.
- An optional `acevo_experiment.txt` in `%LOCALAPPDATA%\ACEvoPerf\` changes one thing for a launch, read at setup and named in the log. `tile_pool_mb = <MB>` makes the game build its texture tile pool at that size through its own setting, and `gpu_decompression = off` hands DirectStorage a configuration with GPU decompression disabled. Deleting the file ends the experiment.
- An optional `acevo_leave_out.txt` beside it names fixes the launch goes without, one a line, `far-mirrors`, `draw-threads`, `physics-rest`, `visible-triangles`, `tile-parts`, `old-ground`, `old-memory`, `old-shapes`, `traffic-ground`, `own-moment`, `car-pictures`, `pool-sizing`, `culling`, `ground`, `ground-detail`, `ground-room`, `texture-entries`, `texture-order`, `texture-loads`, `model-pieces`, `skeletons` or `decompression`, to find the one behind a fault. The log says which were left out. A line with `passes` or `places` puts a recorder in that rests otherwise, the count of what each pass draws and the places of all things drawn. Both work on every draw and slow the game's threads, so they stay out of a run whose speed counts. A line with `stereo`, `triple` or `quad` has the game draw the views of a headset, of three screens or of a headset with four of them into its normal window, by switches of its own. An agent running inside a packaged app writes it from a terminal of the user's own, since Windows keeps such an app's new files under `%LOCALAPPDATA%` to itself.

## Saving a drive as a replay

- A development build has the game record free roam, which it leaves out by itself, and Ctrl+Shift+F9 has it save the drive so far as one of its own replays. It needs the game in front.
- Windows' information sound says that the game took the save up, and its error sound that nothing was recorded or the save was not done.
- `[testbench]` lines in the mod's log say that the save was asked for and that the game took it up. The game's own log says `Saving replay` and `Replay saved`, or why not. The picture stands still for about a second meanwhile.
- The file goes to `Replay\Temp` under the game's folder in Saved Games and shows in the game's replay menu under Auto saved. It carries the driver's name and Steam number, so a copy lives in `logs/` alone.
- `logs/replays/ringwerk-there-and-back.rpy` is the short one for tests, 165 s from the Ringwerk out and back, saved by the owner on 2026-12-25 at 16:49 at the end of the drive `logs/ground-parts-1-20261225`, whose numbers it can be held against. `ringwerk-there-and-back-no-traffic.rpy` beside it is the copy for passes, in the game's list under Saved as the one of 2026-12-25 at 17:00. Four times one of the 23 houses swaps in it, two at about 0:41 and two at about 2:06, and with the swap at twice the distance twelve do, `logs/tools/swaps.py`.
- A free roam replay starts before the world is whole, and a jump in it loads much of the world anew, for up to 39 s. So a measured pass runs from the start without a jump. `docs/systems/replays.md` says what else is known.

## A pass of a replay

The same drive played for two versions of the mod, so what one of them changed shows.

- With the replay playing, Ctrl+Shift+F7 starts a pass, and the same keys stop it. The camera stays as it is until the end, and nobody touches the game meanwhile. Traffic is made up anew each time, so passes that are compared play a copy of the drive whose traffic is set to off, as `docs/systems/replays.md` says. The one of 2026-12-24 lies in `logs/replay-drive-20261224/`.
- The pass plays the replay twice from its start to its end. The first run is for the speed. The second keeps the finished picture every 2 s of the replay's first 20, and ten a second from there on, which shows what pops up in one frame and what fades. Before each run the replay stands at its start until the world is loaded, 60 s at most, and the log says how many loads were still open.
- Windows' information sound marks the start, the end of the first run and the end of the pass, and its error sound that no replay was playing or the pass was stopped. A pass of a five minute drive takes about 11 minutes.
- So at the start of the second run the replay goes up to one and a half times as fast for half a second in every two, and from 0:20 on at the speed of the frames against 60 a second, which looks as if the game slowed down and caught up. Tell the owner before a pass that only the first run is to be watched. He took it for a fault on 2026-12-25.
- For the last half second before each picture every frame counts as a sixtieth of a second, whatever it took, and the last one ends on the picture's moment. The replay, the camera and the world all go by that, so every pass shows the same moment from the same place. In between it all runs at its own pace.
- Each pass has a folder of its own in the launch's session folder, `replay-1`, `replay-2` and so on. `frames.csv` has a line for each frame of the first run, the performance counter, the frame's length, the second of the replay it showed and where the camera was, the way it looked and its field of view. The three `ahead` numbers point behind the camera, so the way it looked is their opposite. `pictures.csv` has the same for the second run. `pictures/` holds the pictures as `.bmp`, named by the millisecond of the replay, 6 MB each at 1920 by 1080, so a pass of five minutes takes about 18 GB and the short replay's 9 GB. Old ones go on the owner's word.
- `acevo-tools replay <old> <new> --again <old>` holds two of these folders against each other, the second pass of the old version as `--again`. It gives the frame rate, the 1 percent low, how many frames took longer than one at 80 a second, the texture memory and the card's clock and heat, then the places of 2 s that got slower or faster and the pictures that changed, the ten most changed of each. Those pictures go side by side into `compared/` in the new pass's folder, old, new, and the new one dark wherever nothing changed.
- Only what differs by more than the two passes of the old version do counts as a change. The limit is what that very place or picture differed by, or what 19 of 20 did, whichever is more.
- A place where the cameras lie more than 2 m or 5 degrees apart is left out, and a picture where they lie more than 5 cm or 0.3 degrees apart. The tool says how many were.
- Pictures are compared by squares of 16 texels, by their colour and their detail, since grain, wind and the smoothing of edges move single texels in any two passes. A texture gone to mush keeps its colour and loses its detail.
- What the development build's recorders themselves cost in frame rate has not been measured. So its drives are held against each other and never against a player build.
- Passes are held fairly only at the same clocks and with a texture pool of the same size, which the game picks as it starts. The tool says so where they differ, from the session's `gpu.csv` and `acevo_pools.csv`.
- The baseline is the two passes of 2026-12-24 with every fix on, `logs/pass-3-every-fix-20261224/replay-1` and `replay-2`, of commit 1530627. So a new version needs one pass, `acevo-tools replay <replay-1> <new> --again <replay-2>`. What they showed is in `docs/research/one-drive-with-and-without-the-mod-2026-12-24.md`.
- Two passes of one version differ by about 1 ms a frame at 19 of 20 places, so a smaller gain at a place needs more passes, while the whole drive's figures say more.
- Pictures from 1:46 to 1:54 of that drive have leaves right in front of the camera, which move by themselves, and say nothing.
- A pass and its pictures stay in `logs/`, as every session file does.

## Turns within one drive

- Ctrl+Shift+F6 has a development build turn the fix under test off and on again every 4 s, in a drive as in a replay, and the same keys stop it with the fix on. That is the far mirrors since BUILD-049, and was the threads that draw and the check of single triangles before. Windows' information sound marks the start and the end, and nothing the turns between, so the driver looks for a change in the picture without being told when.
- Ctrl+Shift+F4 turns the sleep of the physics off and on, one press each, with `the sleep of the physics is on at` or `is off at` in the log. What it wins is heat, which takes minutes to show.
- Each turn has a line in the mod's log, `the fix under test is on at` or `is off at`, with the performance counter that PresentMon's frames carry too. `logs/tools/turns.py <session>` holds the frames of each turn against those of the turns before and after it, which show nearly the same place. A change of the camera in a turn spoils it, since the clouds are drawn whole for a second, so `logs/tools/farturns.py <session> -v` leaves such turns out.
- The half second after each turn is left out, since frames on their way still show the turn before.
- `acevo_recording.csv` has four times a second how many stretches of each kind of pass the game's threads recorded, how long all of them took and the longest, with all the mod did in them. Kinds 0 and 1 are the depth passes and 10 the main one.
- From outside the game, `logs/tools/threadcpu.py AssettoCorsaEVO.exe <csv>` writes down every 2 s how much processor time each thread took, and `logs/tools/spin.py` with the same arguments where the game's own threads are, some 45 times a second. The second one halts each thread for the look, so neither runs in a drive whose speed is held against another. They end with the game or once `<csv>.stop` is there.
- Two drives are held against each other only at the same places driven the same way, `logs/tools/cellturns.py`, and a replay's speed only with the card's clock beside it, `logs/tools/whole.py` and `clockin.py`. A hot laptop runs its card some 6 percent slower. PresentMon's idle time of the card can read zero where the card's own steps show it waiting, so `logs/tools/startwait.py` is the one to believe.

## Why one drive is slower than another

Every development build writes down what it takes to answer this, since BUILD-047.

- `acevo_steps.csv` has a row for each frame of the game's own thread, with the performance counter, the frame's length in microseconds, whether every stamp is there and each step of 30 microseconds or more. A step is named by where the call that starts it stands in the exe, and it lasts until the next stamped call. `79E02D` is the wait for the card at the top, `79FBC1` and all of `8FD` and `1FB` to `1FC` the drawing, `9E4` to `9E6` and `9CE` to `9D5` the update of the world. The 326 calls stand in `crates/acevo-sys/src/game/frame_calls.rs`, and `logs/tools/pickcalls.py` picked them.
- `acevo_jobs.csv` has every fourth frame laid out in time, since BUILD-048. Its steps are `place@start:length` and its jobs `function@start:length/thread`, in microseconds from the frame's start, and a job that waited and went on elsewhere has both threads. `logs/tools/jobs.py <session>` lists the jobs by their time and says which one each wait ends with, and `--frame <n>` prints one frame whole.
- `acevo_ground_steps.csv` has a row for each run of the job that lays out the free roam ground, as `acevo_steps.csv` has for a frame.
- `acevo_threads.csv` has once a second how much of a core each of the game's threads took.
- `logs/tools/machine.py <csv>` runs beside the game and writes down every 4 s how fast the processor runs, how much of it is in use and what every other program takes. It goes into the session's folder as `machine.csv`.
- `logs/tools/why.py <session> <session>` holds two drives against each other at the places both went through the same way, and names the steps, the threads, the clocks and the programs that differ. A session may end in `@hh:mm:ss-hh:mm:ss` for a part of it and in `:on` or `:off` for the turns of one kind.
- The mod's log ends with the longest steps of the game's thread, their mean and their longest.

## Pictures with and without the check

- With a replay playing, Ctrl+Shift+F5 has it play from its start and stand still every 2 s. A replay draws no mirrors, so those have to be looked at in a drive. The camera gets 90 frames to come to rest. Then the moment is kept four times, with the check, without it and both again, 24 frames each, so the smoothing over time has forgotten the one before. After the last one the replay plays once more with the turns above, for the speed. The same keys stop it. The copy without traffic is the one for it, and of the two the one of 307 s from 2025-12-24 at 11:00, whose second 74 is the forest the owner had 50 fps in. The short one never comes nearer to it than 515 m. The long one takes about 18 minutes and 612 pictures, 3.8 GB.
- They go into `replay-1/pictures/` of the session, the moment in seconds with 1 and 3 behind it for the check and 2 and 4 for none. `logs/tools/pairs.py <session>/replay-1` holds with against without and against what two of a kind differ by. `logs/tools/pairsheet.py` puts the four of a moment side by side, and `logs/tools/pairmove.py` looks for each square near its place where the camera drifted.
- `logs/tools/framegroups.py <session>` splits the card's time a frame into the depth lists, the main lists and the check's own, for the turns on and off.

## The jump test

- In a replay, Ctrl+Shift+F8 has a development build jump about in it by itself, 30 jumps to the same places at the same pace, and the same keys stop it. It is there to bring on BUG-015 with the fixes and with them left out.
- A jump waits until the world around the last one is loaded, which it takes from the open loads, 45 s at most. Every third follows the one before it after 0.8 s.
- Each jump has a line in the mod's log before it is made, so after a crash the last line names the one it came with. Windows' information sound marks the start and the end, the error sound that no replay was playing or the test was stopped.

## The watch over the ground's textures

- A development build holds the textures the ground's materials name against the ones the game deletes, on every frame, and says so in the log as it starts. It changes nothing in the game, and it stays on where `texture-entries` is left out. The read costs some 50 microseconds a frame, which both builds of a comparison carry alike.
- Three findings get a line, the first 60 of them. The game deleted a texture and the ground's next frame is still drawn with it. A ground material names another texture than before, with how long ago that one's number was given back. Another material's values are written over a ground material's on the card, or over the ground's own.
- The summary at exit counts them all. Leaving free roam deletes the ground's textures with the ground, so it counts some as deleted while named, and the line after it says how many the ground was drawn on with. With none of any kind, the ground's numbers were right in the game's own memory for the whole session, so a wrong one came about on its way to the card.
- `docs/systems/texture-numbers.md` says what these numbers are.

## A crash dump of the graphics card

NVIDIA's Nsight Graphics brings a monitor that writes a dump when the card faults, for a game that has no support for it. The dump names the address, every texture that lived there with the times it was made and deleted, and the shader. Used on 2026-12-23 with version 2026.4.1 and driver 621.47.

- The driver has to track the game, and it reads that as the game starts. `nv-aftermath-control.exe` sets it for a list of programs and needs an administrator. **It cannot take this game and does not say so**, since NVIDIA ships a driver profile for the game and a program fits in one profile only.
- So the two settings the tool uses, `0x110992` with 1 for on and `0x110993` with 0xE for resource tracking and shader debug data, went onto the game's own profile through NVIDIA's driver settings interface. Both come off again afterwards, since the tracking slows the game.
- No sign of it shows before a crash. What proves it is the text `Initialize AftermathManager, flags=0x0000000e` in the running game's memory. The list tool's `--print` does not prove it.
- `nv-aftermath-monitor.exe --crashdump-dir <folder> --debuginfo-dir <folder>` runs beside the game. The card stands still for some seconds, then the dump is there, and a window offers to open it.
- `nv-aftermath-format.exe` prints a dump as text. `GFSDK_Aftermath_GetShaderHash` in the library beside it gives the hash of a shader file, so hashing every shader in the exe finds the one a dump names.
- The ticks in a dump are Windows' own milliseconds since it started, so one reading of the clock and the tick count together turns them into times of day.
- A dump stays in `logs/` like every other session file.

## acevo_diag.csv

- Four rows a second, from a thread of the mod's own.
- `counter` is the performance counter, the clock PresentMon stamps frames with.
- `time` is the local time, as in the game's log and the mod's.
- `video_used_mb` and `video_budget_mb` are the video memory the game uses on its GPU and the budget Windows gives it there, which is what the game sizes its pools from.
- `shared_used_mb` is the system memory the game uses through the GPU.
- `commit_mb` and `working_set_mb` are the process's committed memory and working set.
- A value that could not be read is left empty, and the log names the first failure.
- Every 10 s the log gets one line with the video memory in use, the budget and the peak in those 10 s.

## acevo_pools.csv

- Four rows a second beside the diagnostics CSV, with the same `counter` and `time`.
- `tiles_used`, `tiles_total` and `tiles_peak` are the texture tile pool's 64 KB tiles, read from the objects the game hands its pool sizing at startup.
- `mesh_budget_mb` is the mesh streamer's budget, and `tile_waits` the passes texture loads made through the wait for a free tile since the row before, each a moment the pool was full.
- `mesh_w80` to `mesh_wb8` are raw words of the mesh budget block, kept while the meshes' use is still to be found.
- Every 10 s the log gets the pool's use and the most tiles in use in those 10 s, and, where loads waited, how often and how long the frames stood still meanwhile.
## acevo_streamer.csv

- Four rows a second beside the pools, what the game's texture streamer left after its last pass. Its places are those of 0.10.2.
- `state` is 0 between two passes, 1 where one is due and 2 while one runs. A pass is due every second, so a 2 that stays means the pass hangs.
- `capacity` is the pool in 64 KB tiles. `kept_out` is what it cannot share out, the tiles of textures it does not look after and its margin of 1,024, and `shared_out` the rest, never below 0. Since BUILD-025 it grants the tiles of textures that ask for nothing to no other, which the counts do not show.
- `asked`, `granted` and `granted_tiles` are the finer levels its textures wanted, the ones that fit and their tiles, and `textures` how many it looks after.
- `pending_tiles` is what all loads under way still wait for, and `unfinished_jobs` the loading threads' open jobs. With more than 64 a pass only drops textures, and without `texture-loads` it does so with any.

## acevo_menu_pictures.csv

- Four rows a second once the game shows a menu, what the game and the menu's engine hold of the pictures of the menu, the HUD and the car's displays. `docs/systems/ui-engine.md` has the places, which are those of 0.10.2.
- `waiting` is the pictures a page asked for that still load. `handed` is those handed to the engine and not given back, `handed_tiles` the 64 KB tiles their textures hold and `thumbnails` how many of those textures are thumbnails, as the car selection's are.
- `numbered` and `named` are the pictures the engine knows by number and by address, `unused` and `unused_bytes` the ones no page uses any more. The four are empty where the engine is not the one the mod knows.
- Thumbnails that stay while the engine's counts fall back are held by the game for an engine that has let them go. Where the engine's counts stay too, the engine still takes them for used.

## The textures' files

- Once a second between two passes, every texture the streamer looks after and everything its last pass was asked for. About 200 KB a second.
- `acevo_texture_names.csv` says once which number is which texture, with its size and how many levels it has.
- `acevo_textures.csv` has `loaded`, the finest level counted from the coarsest, `class`, the class its best ask was ranked in, and `detail` and `pixels`, what the card saw of it in the last 60 frames, empty where it saw nothing. The detail less 32 is the power of two of how much of the texture one pixel spans, and `pixels` counts one in 256.
- `acevo_texture_asks.csv` has the asks in the order of their rank, each for one `level` with the `tiles` it adds, and `granted` 0 for the ones that went without. `docs/systems/texture-streamer.md` has the ranks and the classes. Since BUILD-025 the ranks are the mod's own, unless the launch goes without `texture-order`.

## The ground's and the roads' files

- Once a second, for BUG-004, where the ground comes through a road.
- `acevo_ground.csv` has one frame's pieces of ground up to the fourth finest level. `drawn` are the ones the game drew, by their level and their corner in metres, a piece being 32 m wide at level 0 and twice as wide at each next one. `refused` are the ones it asked for whose detail was not there, with the finest level the game itself has `loaded` in that square, 255 for none. The camera is in the middle of the pieces of level 0.
- `acevo_roads.csv` has every road model the mesh streamer looks after, by the number in its file's name, with how many `steps` of detail it has, the one the last frame `wanted` and the one `loaded`, both counted from the coarsest, and its distance as the streamer takes it.
- `acevo_models.csv` counts all models, those in the last pass's list, those `short` of what they want, the loads and drops since the start, the drops that wait for their 2 s and the loads the budget held back.
- The mod's own log says once where blocks of the finest ground have been on their way for 5 s.

## The files of what is drawn

- For BUG-028, where things flash in other places. The lists the game makes of a frame are copied on their way to the card and looked through on a thread of the mod's own. `counter` is the performance counter, as in `acevo_diag.csv`, and `frame` counts the starts of frames since the launch.
- `acevo_frames.csv` has a line for each frame. `things` are the cars, people and all else drawn one by one, each once, and `moving` the ones whose place differs from the last frame's. `upload_at_the_end` is how many bytes of the frame's upload buffer were taken as it ended, and `upload_at_the_next` how many as the next one started. Both are empty where they did not read. Any difference was written after the frame was on its way to the card.
- `acevo_places.csv` has the odd things, 64 a frame at most. `strange` is one whose last place, as the game gives it, was within 2 cm of nothing in the last frame. `jerked` is one that moved by 0.1 m more or less up or down than in the frame before, or 1 m to the side. `mesh` tells one mesh and detail step from another, `wide`, `high` and `long` are its box. Then come its place, its last place and how far it had moved in the frame before, in metres with the height second.
- `acevo_instances.csv` has a line for each write of instances, for houses, roads and plants, with where the first of them lies on the card and stands in the world.
- A stop of the game moves everything farther in one frame, so a jerk counts where others beside it did not jerk.
- **The places are held from the camera**, which the recorder does not know yet. So nearly every moving thing counts as `strange`, and neither word says that something jumped. Until that is put right the file is read as a list of all moving things, 64 a frame at most. A thing's place a frame ago less its last place now is the camera's own step, `logs/tools/jumps3.py`.

## The files of the physics' steps

- For BUILD-035, where a frame is to show its own moment. The physics makes a step of 3 ms on a thread of its own, and a frame takes the cars as the last step left them.
- `acevo_clocks.csv` has a line for each frame that takes cars. `frame_counter` is the performance counter at the top of the frame, `frame_ms` the game's own clock then and `took_s` how long the frame before took, as the game goes by it. `taken_counter` is the performance counter as the frame takes the cars, and `step_end_ms` the end of the step they are from, on the clock of `frame_ms`.
- `acevo_cars.bin` has every step, one behind the other. Each starts with 32 bytes, the performance counter (`i64`), the step's end and the physics' own time in milliseconds (`f64` each), the number of cars and the bytes of cars that follow (`u32` each). Then come the first two cars, `0xB28` bytes each as the game has them. The file stops at 1 GB, after some nine minutes, and the summary says how many steps found no room.
- What is known of a car's bytes is in `docs/systems/physics-and-the-frame.md`. The file has the cars as the physics left them, with the fix or without, and `acevo_clocks.csv` the clock before the fix reads it again.

## The file of the long frames

- **Off unless asked for.** The look at the threads ended the game once as it was paused, TODO-026. A launch only does it where a file `acevo_look_at_threads.txt` lies in the development build's home folder, whatever is in it, and there is no `acevo_stalls.csv` otherwise.
- For BUILD-037, where the game's threads are looked at to name what holds them up. `acevo_stalls.csv` has a line for each look at a thread in a frame that took over 8 ms longer than the middle of the last 31, and in a step of the physics that came over 5 ms late. One frame in 500 is kept whatever its length, to hold the long ones against.
- `event` numbers the frame or step, `kind` says which it was, `start_counter` is the performance counter as it started, `length_ms` how long it took and `usual_ms` how long those before it did. `at_ms` is how far into it the look came. `thread` is `game` or `physics`, and `calls` where that thread was, the innermost call first, each as a file and a place in it.
- The game's thread is looked at every 2 ms once a frame has gone on for 10, and the physics' once a step is 4 ms after the last. A look holds a thread for some 15 microseconds. It cost a busy one some 60 in a test of its own, with what it has to fetch anew, so a usual frame of 15 ms pays for two or three. The summary says how long they held a thread in the launch.
- Since BUILD-039 two more kinds of threads are in `thread`. `holds the lock: <name>` is the one that holds the lock the game's or the physics' thread waits for, where that is one of Windows' critical sections, as the graphics driver uses them. It is found from the registers the waiting thread kept, and looked at right after it. Other locks, such as a mutex of the C++ library, are not followed.
- And once a frame has gone on for 4 ms longer than usual, every thread with ` Worker ` in its name is looked at too, under that name. Those do the game's jobs. The game's threads are gone through for them every 10 s, never while one of the two is looked at. A second line of the summary counts both kinds. The build of `logs/diag-9c2b813` took up to 17 GB of memory for this, so the frame rate of `logs/cleaned-1-20261225` is not to be trusted from 15:33 on where the game's working set falls in `acevo_diag.csv`.
- `logs/tools/stall_names.py <session>` adds the looks up by the functions of the exe, those in long frames against those in usual ones. `stall_who.py` says who held a lock and what the workers were at, `stall_one.py` prints the looks of one moment, `stall_waits.py` who waited for jobs, `stall_tiles.py` the frames held in the driver, and `stall_kinds.py` sorts the frames by what held them. `dllname.py` names a place in one of Windows' own DLLs.

## The file of the placed textures

- For BUILD-040, where a loading thread holds the graphics driver up as it places the tiles of a texture. `acevo_placings.csv` has a row for each texture, written as its last tile is placed.
- `end_counter` is the performance counter then. `tiles`, `stretches` and `regions` say how large the call was, the last two being the entries of its two lists. `took_ms` is all of its parts together and `longest_ms` the longest one. `parts` has each part as its tiles and its time in milliseconds, in their order. The time holds any wait for the driver's lock too.
- A launch that goes without `tile-parts` has no rows, since the mod then does not stand at that call.
- `logs/tools/placings.py <session> [from to]` sums them up by their size and lists the slowest.

## The file of the models that fade

- For BUILD-041, where all that stands around a track fades. `acevo_fades.csv` has a row for each model the rule picks, written as it loads.
- `ends_over_m` is the stretch past `drawn_to_m` over which the whole model fades away, 0 for one that is drawn for ever.
- `steps` has each step of its detail as the distance it started at in the file, the one it starts at now, the width of its fade to each side and its triangles, as in `30>60~12:4685`. In the picture the distances are farther, 1.82 times with the owner's settings.
- A launch that goes without `model-fades` has no rows. One without `farther-houses` alone keeps the distances and fades.

## exceptions.log

- The development build writes every exception raised in the game's process to `exceptions.log` in the session folder, so the mod's log stays readable. It writes one line each, within a quarter second of the raise, stamped with the time it was written and scrubbed as the log's lines are.
- A line names the C++ type where the exception is a C++ `throw`, its code otherwise, the thread by its name, and the return addresses from the raise down as module and RVA, the newest first.
- The handler records and passes every exception on, so the game's own crash logger still sees it. Windows' notices for thread names and debug output are left out.
- NVIDIA's camera overlay raises two C++ exceptions at every startup, so an `exceptions.log` with none means the handler did not run.
- Where exceptions come faster than 256 a quarter second, the oldest are lost and one line in the mod's log says how many.

## gpu_steps.csv

- The development build times on the GPU each command list the game hands its graphics and compute queues, with timestamps it places between the game's own lists in the same submission. It learns the game's device from the first DirectStorage queue the game creates, then hooks `ExecuteCommandLists`. Copy queues pass through untimed.
- One row per timed list, `start_counter` and `end_counter` the performance counter at its start and end on the GPU, the clock PresentMon stamps frames with, then `gpu_ms`, `queue` and `step`.
- A step is the list's own debug name where the game gave it one, else `unnamed list <n>`, its place in its submission. A queue is its own name, else its kind and number, such as `direct queue 1`.
- Every 10 s the log names the five steps with the most GPU time, as milliseconds of GPU time a second. At exit the summary gives every step its share of the timed GPU time, says how many lists the game named, and how many submissions went untimed.
- A submission goes untimed where the timer has no room at once or another thread holds it, and the game's call goes on unchanged. The hook never waits.
- Compute work overlaps graphics work, so the shares are of the summed GPU time, not of the frame.
- A test in `acevo-hook`, run by hand with `cargo test -p acevo-hook --lib -- gpu_timer --ignored`, drives the timer against this machine's GPU and the game's `dstoragecore.dll` through `ACEVO_GAME_DIR`, with no launch.

## PresentMon

- PresentMon is Intel's frame timing tool (github.com/GameTechDev/PresentMon), signed by Intel, and it reads the frames from Windows without touching the game. Version 2.5.1 measured 0.9.1 alongside the C++ mod and agreed with it.
- Start it before the game, writing into the run's folder in the repository, `logs/<session>/`. It runs without elevation, but lists the game as `<unknown>`, so it records every process and the game's rows are picked by process id afterwards.

```powershell
PresentMon-2.5.1-x64.exe --output_file logs\<session>\presentmon.csv --qpc_time --v2_metrics --session_name acevo --stop_existing_session --no_console_stats
```

- `--qpc_time` writes each frame's start as a performance counter value, so its rows line up with the CSV's `counter`.
- It is stopped after the game quits with `--session_name acevo --terminate_existing_session`, which also flushes its file. The file reads short while it runs.
- The NVIDIA overlay runs a PresentMon session of its own, which `--stop_existing_session` takes over.
- Where it reports that access is denied, it runs from an elevated prompt.

## The GPU's clocks and heat

- NVIDIA's `nvidia-smi`, which ships with the driver, logs the GPU's graphics clock, temperature, power, load and slowdown reasons once a second without touching the game, so a slow launch can be told apart from a hot laptop.
- Its own `-l 1 -f <file>` holds the lines back and loses them when stopped, so a small loop asks once a second and appends each answer as it comes, into `logs\<session>\gpu.csv`, with `--query-gpu=timestamp,temperature.gpu,clocks.gr,clocks.mem,power.draw,power.limit,pstate,utilization.gpu,memory.used,clocks_event_reasons.active,clocks_event_reasons.sw_power_cap,clocks_event_reasons.hw_slowdown,clocks_event_reasons.sw_thermal_slowdown,clocks_event_reasons.hw_thermal_slowdown --format=csv,noheader`.
- On 2026-12-13 the reference machine's GPU held 1747 MHz at 64 to 86 C with no slowdown through two to four minute drives.
- A drive that has to prove a fix runs on a card without an undervolt or an overclock, since either can crash the game by itself. Two drives are only compared where `gpu.csv` shows about the same clocks.
- After `DXGI_ERROR_DEVICE_HUNG` the Windows system log is read first, source `nvlddmkm`, event 13. An `Illegal Instruction Encoding` there, or the same fault weeks apart in the same corner of the chip, the same GPC and SM, points at the card's settings before the mod.

## After the run

- Once the game has quit, the files in the launch's folder under `%LOCALAPPDATA%\ACEvoPerf\sessions\`, the newest one there, are copied into `logs/<session>/` beside `presentmon.csv` and `gpu.csv`, with the game's newest log and any Steam screenshots. Git ignores that folder. A game log names the player's Steam account, so it is never committed.
- **A launch is kept once.** After the copy the launch's own folder goes, by `logs/tools/clean_sessions.ps1`, which deletes only folders whose every file lies in `logs/` too. By 2026-12-25 the doubles had taken 59 GB. A replay pass with ten pictures a second takes 8.7 GB, so its pictures go once they are read, on the owner's word. `cargo mutants` leaves its copies in the temp folder where a run is cut off.
- `acevo-tools frames logs/<session>` sums it up per stretch, frame rate, 1 percent low, GPU busy, video memory, the tile pool and the GPU's clocks, picking the game's process by itself or taking `--pid`.
- A frame belongs to the quarter second whose CSV row has the last `counter` before its start. The local time lines the CSV up with the game's log, such as its load and pool sizing lines.
- `acevo-tools steps logs/<session> [NAME=HH:MM:SS-HH:MM:SS...]` gives each GPU step its mean and 95th percentile milliseconds a frame in each stretch, the whole session where none is given, and names the steps that differ most between the first two stretches, such as free roam against a track. A timed list counts toward the last frame that started at or before it. A stretch with no frames gives each step's total instead.
