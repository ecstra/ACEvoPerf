---
name: engine-flags
kind: doc
description: the engine's gflags, which ones matter, and how the mod sets them
updated: 2026-12-04
links: [decisions/DEC-002-flags-by-memory-write.md, decisions/DEC-022-every-card-gets-a-size-and-the-pick-is-checked-after.md, memory/release-build-ignores-gflags-cli.md, docs/foundation/proxy-architecture.md, docs/research/mesh-level-of-detail-2026-09-14.md]
author: ecstra
editor: ecstra
---

# Engine flags

The engine declares 216 gflags (126 bool, 32 double, 31 string, 27 int32). Names, files,
defaults and help text are in `tools/data/gflags_full.tsv`, recovered from the exe. The release build
does not parse them from the command line (see the memory `release-build-ignores-gflags-cli`), so
the mod writes their storage directly (DEC-002, `ScanFlags` in `src/engine/flags.cpp`). On 0.9.1 the
runtime scan lists 217, one more than the table, and places the storage of the 186 that are not string
flags, in about 200 ms. It walks back from each registration only as far as the one before, so a flag
it cannot place is refused rather than written somewhere else, which is every string flag, whose storage
is never loaded the way the others' is. Until 2026-09-24 the walk reached further, and its 203 on 0.9.0
and 204 on 0.9.1 counted string flags holding a neighbour's two addresses, never written.

Any bool, int32 or double name from the table works in the `[flags]` section of the ini as
`name=value`. Unknown names, string flags, and a value that is not a whole number for an int32, a number
for a double or one of 1, 0, true, false, yes, no, on or off for a bool are reported in `acevo_perf.log`
and skipped. A `tile_pool_mb` that is not `auto` or nine plain digits at most falls back to `auto`,
since an unwritten pool with the canonical flag on takes the whole define.

## Flags that matter for performance

| flag | default | effect | status |
|---|---|---|---|
| `enable_pso_cache` | false | keeps compiled pipelines in `Saved Games\ACE\pipeline.library` and hands them back at later loads | shipped on until 0.3.1, off from 2026-09-12 for BUG-015, on again from 2026-09-15, out of the shipped ini since 2026-10-08 because it draws some materials wrong (BUG-039, DEC-024) |
| `no_intro` | false | skip intro scenes | on by default in the mod |
| `force_canonical_pool_sizes` | false | fixed pools instead of the dynamic budget, each at the `texturePoolSize` define (1433, 2048, 3072 or 6144 MB for Low to Ultra), and with `tile_pool_mb` set it only sets the mesh budget | on by default, DEC-005 |
| `tile_pool_mb` | 0 | tile pool size in MB, honoured with or without the canonical flag (`0x1C80EC4` returns before the flag is read), created once at start | `auto` by default, a table of 256 to 3072 MB by the card's memory, or with `[experimental] tile_pool_from_budget` on the video memory Windows grants the game less a reserve that grows with the display's size, up to 6144 MB and never below the table, written for any adapter at all including one reporting no dedicated memory, since the canonical flag takes the whole define when it is not written, DEC-005, DEC-022, DEC-025 and DEC-027 |
| `texture_tier0` | false | "Force Texture Tier 0" pins every texture to its lowest tier, tile streaming stops | never enable |
| `ui_force_resource_preloading` | false | preloads 1037 interface files (181 MB) at start, no measurable effect | measured, off |
| `no_gi` | false | disable global illumination | **measured 2026-09-12: 3.2% of frame time and 416 MB of VRAM, and not shippable** |
| `gibake_probes_per_frame` | 16 | GI probes rendered per frame | **measured 2026-09-12 at 2: zero, a dead knob** |
| `car_update_animations_budget`, `car_update_complete_budget` | 3, 2 | non focused cars updated per frame | documented |
| `disable_dynamic_track` | false | skip rubber and marbles simulation | documented |
| `disable_vrs` | false | variable rate shading off | documented |
| `minimumcores` | false | shrinks thread pools 5/6/2 to 2/2/1, measured | never enable |
| `log_pso_on_creation` | false | one debug line per pipeline state object | **dead: written correctly, emits nothing in the release build** |
| `veh_crashdumps`, `dumplevel` | false, 2 | the game's own crash dumps | TODO-003 |

## Verified effects

`minimumcores=true` changed the game log's thread line from `Render: 5 - Physics: 6 - Loading: 2`
to `2 - 2 - 1`, and `force_canonical_pool_sizes=true` produced the `canonical sizes forced` lines
with 1433 MB pools, both on 2026-09-05. The pool sizes follow a rule read from the exe on
2026-09-06, which gives two render, two physics and one loading worker always, then one more worker per
logical processor beyond eight in the order physics, render, physics, render, loading, so 16
logical processors give 6, 5 and 2. `minimumcores` skips the extra workers. `no_intro` has no visible trace in the log yet.
`texture_tier0=true` on a four minute drive of 2026-09-05 cut tile traffic to 1.3 GB with whole
minutes at 1 MB (lap one moved 8.3 GB in fourteen minutes) and the owner saw the car stuck at
low detail. `ui_force_resource_preloading=true` logged the preload but the owner felt no change.

`no_gi`, `gibake_probes_per_frame` and `log_pso_on_creation` were measured on 2026-09-12 from a
fixed parked view, three runs aligned by seconds since the load ended. Global illumination costs
3.2 percent of frame time and 416 MB of video memory, the probe count recovers none of either, and
the pipeline log line does not exist in the release build. Full numbers and the protocol in
[engine-flags-in-game-2026-09-12](../research/engine-flags-in-game-2026-09-12.md). The protocol is
the reusable part, since this laptop loses 8.3 percent of its frame rate in 105 seconds of standing
still, so any pair not aligned on thermal state measures the cooler.

## The scan survives a game update

The game went to 0.9.1+release.6 (exe of 2026-09-07, installed by Steam on 2026-09-11) and the
mod's scan needed no change and logged `scanned exe in 78 ms: 4 ctor candidates, 204 flags (204 typed)`,
one flag more than 0.9.0's 203, the same four constructor candidates, and all four shipped
flags written at their new addresses with the staging cap and the 1024 MB pool applied. The
addresses moved, the names did not, which is what the scan is for. The one flag 0.9.1 adds has
not been identified, `tools/data/gflags_full.tsv` is still the 0.9.0 dump.

That update also moved the owner's install from a folder outside Steam to
`steamapps\common\Assetto Corsa EVO`, and it did not replace `dstorage.dll`, so the mod kept
running across it.
