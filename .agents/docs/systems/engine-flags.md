---
name: engine-flags
kind: doc
description: the engine flags, why the command line cannot set them, how the C++ mod found and wrote their storage, and the harmful or dead ones
updated: 2026-12-25
links: []
author: ecstra
editor: ecstra
---

# Engine flags

Everything here was learned on 0.9.0 and 0.9.1, so each fact needs rechecking on 0.10, all but the
section on 0.10.2.

The engine declares gflags, 216 on 0.9.0 (126 bool, 32 double, 31 string, 27 int32) and 217 found
on 0.9.1. Names, defaults and help text were recovered from the 0.9.0 exe.

## The command line does not set them

- `--name=value` does nothing in the release build. A whitelist function (`0x6A27C0` on 0.9.1) reads
  14 single dash switches, among them `-no_intro`, `-dx12_dred`, `-direct`, `-freeroaming_psw`,
  `-log_file=<path>`, `-log_off`, `-vr`, `-url` and per logger levels such as `-log_info=<logger>`
  and `-log_debug=<logger>`.
- The level switches are the useful exception. Loggers the engine creates later read the name lists,
  so `-log_info=meshStreamer` turns on the mesh streamer's own line. Logger names are case sensitive.

## How the old mod wrote them

- Every flag registers itself at startup through one constructor per type,
  `FlagRegisterer(name, help, __FILE__, &FLAGS_x, &FLAGS_nonox)`, a stable code pattern.
- Pass one scanned `.text` for `lea r9, [rip+x]` pointing at a `.cpp` or `.cc` string with a call
  within 90 bytes after it. Call targets hit three times or more were the constructors, each typed by
  a few well known flag names.
- Pass two took every call to a constructor, the name from the last `lea rdx` before it and the
  storage from a `lea rax` followed by `mov [rsp+20h]` or `mov [rsp+28h]`. It walked back only as far
  as the previous registration, so a flag never took a neighbour's storage.
- String flags were refused, since their live storage is a pointer the exe fills during static
  initialisation, after `DllMain`.
- It wrote the values at attach and again after the first DirectStorage factory, in case a static
  initialiser reset one. The scan took 78 to 200 ms and survived the 0.9.0 to 0.9.1 update unchanged,
  since names stay while addresses move. On 0.10 the old 0.4 mod's scan still found its flags.

## Read on 0.10.2

`acevo-tools exe flags [FILTER]` lists the flags of the installed exe and `exe flag NAME` says where one is kept and used.

- `physics_late_latching`: false, meant to move the camera ahead of the last physics step. Its result is written over right after, so it does nothing, BUG-028.
- `traffic_ground_snap`: true, sets traffic cars near the camera onto the ground by a ray.
- `traffic_ground_snap_distance`: 50.0, how near in metres. Cars jump for a frame as they cross it, BUG-028.

## Harmful or dead flags

- `texture_tier0`: pins every texture to its lowest tier and stops tile streaming. Never enable.
- `minimumcores`: shrinks the render, physics and loading pools from 5, 6 and 2 workers to 2, 2 and
  1 on 16 logical processors. Never enable.
- `no_gi`: saves 3.2 percent of frame time and 416 MB of video memory by dropping global
  illumination. Not a fix.
- `gibake_probes_per_frame`: lowering it changed nothing.
- `log_pso_on_creation`: emits nothing in the release build.
- `ui_force_resource_preloading`: preloads 181 MB of interface files with no felt effect.
- `enable_pso_cache`: off by default on 0.9.1, where on it took 4 to 5 s off a warm load, gave
  nothing while driving, and drew some materials wrong on several cards, fences as glass and trees
  unlit at night. On 0.10.1 it is on by default and preloads the pipeline manifest at every launch.
- `force_canonical_pool_sizes`: sets both pools from the `texturePoolSize` define. On 0.10 with the
  old mod it forced a 1433 MB mesh budget in a run with many slow frames.
- `force_lowest_lod`, `no_instances` and `disable_shadow_depth_rendering`: the only flags near level
  of detail, all destructive, never run.
- `disable_dynamic_track`: removes the dynamic track preset load at every session start together with
  track evolution.
- `ghostcar_enabled`: on 0.9.0 records, saves and loads a ghost lap, and nothing in the exe draws it.

Sources are the C++ mod's brain, `docs/systems/engine-flags.md`,
`memory/release-build-ignores-gflags-cli.md` and `docs/research/engine-flags-in-game-2026-09-12.md`,
plus the header of the C++ mod's `src/engine/flags.cpp`.

