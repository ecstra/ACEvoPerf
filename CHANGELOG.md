# Changelog

Every version of ACEvoPerf and what changed in it, newest first.

## 0.5.0 (2026-12-31)

Full rewrite for game version 0.10.2. The game's 0.10 update already includes most of the fixes from 0.4.

When updating from 0.4 or older, first delete all files in the game's folder that start with `acevo_`.

### Improved

Measured on an RTX 3060 laptop with 6 GB of VRAM.

- FPS in free roam: 60 to 80, 1% low 37 to 59.
- FPS on the map of a full server: 42 to 65.
- Free roam loading time: 24 to 18 seconds.
- Physics thread load: 99 to 32% of a CPU core.
- Faster brand logos in the car list.
- Lower VRAM use.

### Fixed

- Missing roads and buildings after a while in free roam.
- Missing road after leaving the car and walking around.
- Blurry roads, signs and textures.
- Blurry textures after changing graphics settings.
- Terrain and plants popping in at the start of a drive.
- Dark smudges around poles, trees and cars.
- Regular stutter in free roam.
- Stutter when a player leaves the server.
- FPS drop when switching cameras.
- Shaking road and cars.
- Traffic jumping when you get close.
- Jerky traffic on servers.
- Cars thrown into the air or sinking into the ground on grass.
- Car jumping and picture freezing after a pause.
- Game hanging when leaving free roam. It can still take 10 seconds or more to reach the menu.
- GPU crash in free roam.

### Changed

- The mod has its own folder, `acevoperf`. To uninstall, delete it and keep `dstorage.dll`. Verifying the game files in Steam isn't needed.
- Settings moved from `acevo_perf.ini` to `acevoperf/acevoperf.toml`. Each fix can be turned off there.
- The mod turns itself off on game versions it doesn't support and shows a message once.
- A game update can replace `dstorage.dll`, which turns the mod off. Copy the file from the zip again.
- The licence changed from MIT to GPL version 3.

### Removed

- NVIDIA Reflex, which is built into the game.
- Settings for CPU and GPU priority, texture memory, the loading buffer and engine flags.
- The newer DirectStorage version.
- Intro skip.
- The `acevo_mods` folder.

### Known issues

- Not tested on AMD and Intel graphics cards, Linux or VR headsets.
- Occlusion culling is off in VR and on triple screens.

## 0.4.0 for Linux (2026-10-08)

A separate download of 0.4.0 for Linux and Proton.

### Fixed

- Very low frame rates on Linux.
- A broken rear view mirror on Linux.

### Changed

- Texture memory is back to the sizes 0.3.2 used.
- Sizing texture memory from your card and screen, new in 0.4, is off by default. Turn it on with `tile_pool_from_budget=1` under `[experimental]` in `acevo_perf.ini`.

## 0.4 (2026-10-08)

### Fixed

- Fences looking like glass, cars glowing, trees unlit or white at night, your own headlights vanishing and parts of the track flickering, all from the game's shader cache, which the mod no longer turns on (reported by players). If you kept your own `acevo_perf.ini`, delete its `enable_pso_cache` line.
- Experimental: cards with more than 6 GB left with video memory unused, the graphics card working below what it can and the game sometimes hanging (reported by players). Texture memory is now sized at every launch from what Windows gives the game and your screen resolution, and if it causes trouble, set `tile_pool_mb` in `acevo_perf.ini` to a fixed number such as 2048.
- NVIDIA Reflex switching off when you turned off frame time measuring in `acevo_perf.ini`, which are two separate settings.
- NVIDIA Reflex sometimes not turning on at all, and stopping for the rest of the session once the graphics driver resets.
- Turning off `stats` in `acevo_perf.ini` also turning off the sharp trackside screens, the menu styling and any files you put in the mods folder.
- Settings typed wrong or left empty in `acevo_perf.ini` no longer break the game quietly. The log says what was corrected.
- `acevo_perf.log` no longer records where the game is installed or how it was started, so the file you attach to a bug report does not carry your PC's folder names.
- The mod not starting at all when the game sits in a very long folder path.
- A file in the mods folder that replaces the menu styling or the trackside big screens being ignored.
- Part of the game failing to load, instead of using the game's own file, when a file in the mods folder could not be opened at startup.
- A linked file in the mods folder being served empty or cut short.

### Changed

- The mod uses about 60 MB less memory.
- Cards smaller than 6 GB now have less video memory set aside for textures, sized to the card rather than to a 6 GB one.
- Five settings in `acevo_perf.ini` that only ever said to leave them alone are gone. An older ini that still has them works as before.
- The zip now carries Microsoft's license for the DirectStorage file it includes.
- The mod no longer needs or ships `dstorage_orig.dll`. If an older version left one in the game folder, you can delete it.

### Known issues

- Custom tracks are not supported yet. Joining a session with custom track mods installed may crash.

### Game issues

These are the game's own and happen without the mod too.

- With DLSS on, the picture can slide slightly left and right now and then while the camera moves, more in VR, where each eye can shift on its own. The game's motion data is off in those frames.
- Returning to the pits or restarting a session freezes for about a second while the game reloads its track data.
- Grass and trees pop in at set distances, which is how the game's own detail settings work.
- The heaviest menu pages can still hitch for a moment as they open, from the game's own page scripts.

## 0.3.2 (2026-09-18)

### Fixed

- Laggy menus when hovering, scrolling or dragging a slider, worst on the settings, controls and vehicle setup pages.
- Menu pages stuttering as they open.
- Menus in a session running at a third of the frame rate.
- The controls page freezing when it opens and when you click a bindings group.
- Vehicle setup loading twice every time it opens.
- Blurry trackside big screens.
- Your car, the grass and the kerbs going blurry in races with AI.
- Textures reloading the same detail over and over, even with the car parked.
- Uneven frame pacing while driving, which pulled the 1% lows well below the average frame rate.
- Instant frame drops while driving when a HUD warning like Wrong Way goes away.
- A memory leak growing with every track and menu you load.

### Added

- NVIDIA Reflex, for lower input lag on NVIDIA cards.
- High GPU priority for the game.
- The mod now comes with DirectStorage 1.3.0 and uses it in place of the game's 1.2.3.
- `working_set_floor_mb`, off by default, keeps part of the game in memory so Windows can't page it out.
- Developer settings `streaming_trace`, `load_sampler`, `ui_probe`, `hud_schedule_test` and `memory_census` for testing the mod, all off by default.

### Changed

- `acevo_perf.ini` has one line per setting with a short note beside it.
- Diagnostic settings moved to a new `[developer]` section. If you turned one on in an older ini, set it again there.
- The commented out engine flags are gone from the ini. Any engine flag still works under `[flags]`.

### Known issues

- The heaviest menu pages can still hitch for a moment as they open.
- The 1% lows still sit below the average frame rate while driving.
- In a full race, AI cars and some trackside buildings can still look blurry. Texture memory runs out and the game fills it with your own car first.
- Sweeping the mouse or dragging something quickly in the menus can still drop the frame rate for a moment.

## 0.3.1 (2026-09-06)

### Fixed

- With the CSV logs off, `acevo_perf.log` stopped listing slow frames after the first five.

### Changed

- The two CSV logs are off by default. `timeline=1` and `frames=1` in the ini turn them on.

## 0.3.0 (2026-09-06)

The first release.

### Fixed

- Crashes at startup and on car or track changes.
- Missing icons in the vehicle hub and menus.
- Mushy road, tyre and ground textures, worst after restarting a session. Set texture quality to Ultra in the game for the full effect.

### Added

- Texture memory and the loading buffer are sized for your card automatically. A number in the ini overrides it.
- Engine flags can be set in the ini under `[flags]`. The shader cache and the intro skip are on by default.
- Above normal CPU priority for the game, with Windows power throttling off and a finer system timer.
- `acevo_perf.log` in the game folder lists what the mod did. Optional CSV logs record every second and every frame.
- A warning in the log when a laptop's display runs off a different GPU than the one rendering the game.
- An `acevo_mods` folder. Files in it replace the game's files without touching its content package.
- Python tools in `tools/` to look inside the content package and edit the game's settings files.
