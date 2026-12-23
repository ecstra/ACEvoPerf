---
name: replays
kind: doc
description: how the game records, saves and plays back a drive on 0.10.2, and how each mode says whether it is recorded, which free roam answers with no
updated: 2026-12-23
links: [todos/TODO-013-a-bench-that-plays-the-same-run-with-and-without-the-mod.md]
author: ecstra
editor: ecstra
---

Read on 2026-12-23 from the 0.10.2 exe, stamp `0x6B22C5E3`. RVAs from the exe's base. Only what a launch is named for was seen in the game.

## Recording

- The class behind every game mode on the player's side, `ClientGameMode`, makes a `GameplayRecorder` in its constructor, `0x12E5570`. Free roam's `FreeRoamClient`, `0x1486C00`, is one of its children, so free roam has a recorder too, which stands still there.
- Its step, `0x1319E70`, hands every car of the mode to the recorder each time, at `0x131AA59`, `0x131AA93` and `0x131AAC9`. The recorder takes nothing while its byte at `+0xD60` is 0, where it starts, or the one at `+0xD61`, paused, is 1.
- **Each mode says whether it is recorded**, through entry 4 of its table of functions. `0x13A1BB0` asks on every step and starts the recorder through `0x13AA450`. The default is yes at `0x13195C0`, which practice uses. Free roam and the paint shop say no at `0x14B7410` and `0x1A3F8F0`. The races and timed modes say yes once they run.
- So free roam is not recorded in the game as it comes. The launch of 2026-12-23 at 09:48 showed it, with a recording of no length after minutes of driving. The mod's test build points free roam's entry, `0x356FAF8`, at the default.
- The recorder holds the first moment kept at `+0x600` and the last at `+0x18`, in seconds.
- `local.replaysettings` limits a recording to 1,000 s and saves some on its own. The owner's files are 0.6 to 46 MB.
- With free roam's answer turned to yes, 202 s of it made a file of 0.6 MB on 2026-12-23, which loaded and played. It names no car but the player's. The traffic in the replay is not that of the drive. The game starts new traffic for it, seen in its log as `[traffic] Viewer 0 joined`, which differs in each play and goes on by itself while the replay is paused or runs backwards.

## Saving

- `0x13B0190` asks for a save. It takes the `PlatformCore` object and a name, does nothing while a save is already asked for, and fills in who drove and where. The replay button and the game's own saving both call it.
- The next step of `PlatformCore`, `0x13AD990`, then writes the file through `0x13A0D10`, which refuses where the recorder is empty or the track's surface was not recorded yet. The log says which.
- The files go to `Replay\Temp` and `Replay\Saved` under the game's folder in Saved Games.
- A file names the scene, the track, every part of the scene that was loaded, the car and its paint. It also carries the driver's name and Steam number, so it never leaves the machine and is never committed.

## Playing back

- `0x13B24C0` starts one. Where the track is not in the game's content it takes the scene the file names.
- What a mode adds of its own goes through a controller, picked at `0x115FD00`. Time attack, instant race and hot stint have one, everything else gets an empty one, the practice sessions the owner's files come from among them. So free roam would get the empty one as well.
- The game can jump to a place in a replay, pause it, run it at another speed and change the camera and the car.
- The replay being played is the object at `+0x1C8` of the platform object, its byte at `+0x19A0` set. `0x1346EF0` jumps to a moment in seconds, `xmm1`, and `0x13470D0` sets the speed, `xmm1` too, which it keeps at `+0x19B0`, 0 for a pause. The buttons call both from `0x7D7B40`.
- A jump drops and loads much of the world. It queues a few thousand loads, and the game's list of jobs holds a fixed number, past which the game ends, BUG-016.

## Why free roam has no button

The button in the pause menu hangs on `pause_replay_enable`, a setting each game mode's data carries, "Enable the replay button in the pause (esc) menu during the drive". Free roam's menu does not show it.
