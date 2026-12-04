---
name: decisions-index
kind: doc
description: index of every decision taken, newest first
updated: 2026-12-04
links: [INDEX.md]
---

# Decisions Index

Every decision taken, newest first.
Built by the brain tool from the folder it lists.

- [DEC-027](DEC-027-the-tile-pool-goes-back-to-the-table-and-the-budget-rule-is-experimental.md), tile_pool_mb=auto goes back to the 0.3.2 table by dedicated memory, with 0.4's small card steps, and DEC-025's budget rule moves behind [experimental] tile_pool_from_budget, off by default, after 0.4's first day brought a Proton player from 90 fps to 20 and a game that would not start, and no card above 6 GB had ever run the rule
- [DEC-026](DEC-026-work-merges-into-main-after-0-4.md), after 0.4 was cut, work branches cut from main and merge back into it on the owner's word, and no version branch opens and nothing is bumped until the owner names the next version, replacing the version branch of DEC-021
- [DEC-025](DEC-025-the-tile-pool-is-sized-from-the-budget-at-launch.md), the auto tile pool is sized at every launch from the video memory Windows grants the game and the display's pixel count, less a reserve measured on the 6 GB card, up to the game's own 6144 MB and never below the old table, marked experimental, rather than a table by dedicated memory or a pool that changes size during play (superseded by DEC-027-the-tile-pool-goes-back-to-the-table-and-the-budget-rule-is-experimental)
- [DEC-024](DEC-024-the-pso-cache-stays-off.md), the mod stops turning on the game's pipeline cache, enable_pso_cache, which the game ships off, because it draws some materials wrong for players, against a measured gain of a few seconds per load and nothing while driving
- [DEC-023](DEC-023-the-session-free-stays-immediate.md), the session leak fix keeps freeing a finished session at the next connect on the game thread rather than retiring it and freeing it one connect later, because the wait would hold a finished session through a whole load, about 50 MB at the Red Bull Ring and likely 100 to 200 MB at bigger tracks, past the owner's bar, and would close only the copy race
- [DEC-022](DEC-022-every-card-gets-a-size-and-the-pick-is-checked-after.md), the auto sizes cover every card down to 256 MB of tiles instead of standing down on a small one, and the adapter they were picked from is checked against the one the game renders on once that is knowable, superseding DEC-009
- [DEC-021](DEC-021-a-version-branch-collects-work-and-main-holds-the-release.md), work merges into a long lived branch named for the version it is building, and main only moves when that version ships, so main and the published release never drift apart (superseded by DEC-026-work-merges-into-main-after-0-4)
- [DEC-020](DEC-020-responsive-ui-is-one-switch-on-by-default.md), every UI fix ships under one ini switch, responsive_ui, on by default, with the page fixes moved out of the developer probe, rather than a switch per fix or fixes that only run with the probe
- [DEC-019](DEC-019-ui-lag-work-reopened.md), the UI lag is worked again as the one lane after the five deep dives of 2026-09-14, on the owner's pick, UI diagnostics may come back in developer builds off by default and UI fixes ship like any other fix once verified in game, superseding DEC-010
- [DEC-018](DEC-018-a-full-texture-pool-keeps-the-players-car-first.md), with both of BUG-020's fixes in, a full texture pool still holds the player's car and driver at the top rank and ranks AI cars like props, and the owner chose to leave that sharing as the engine has it rather than rank the car's finest levels lower or rank AI cars as cars, because each of those only moves the blur
- [DEC-017](DEC-017-streamer-reload-fix-refuses-the-drop.md), the texture streamer's flip is fixed by refusing the drop of a texture recognised as flipping from its own feedback readings, guarded only by the engine's 1024 tile margin, rather than by correcting the conversion, refusing the reload, deduplicating uploads or standing down whenever the pool is contended
- [DEC-016](DEC-016-agility-sdk-tried-and-removed.md), the Agility SDK was built, made to work by adding D3D12SDKVersion and D3D12SDKPath to the running exe, measured six ways, found to change nothing on any of them, and removed from the mod rather than shipped as a knob
- [DEC-015](DEC-015-bundled-directstorage-core-loaded-first.md), the mod ships DirectStorage 1.3.0 as acevo_dstoragecore.dll and calls the core directly, because the game owns the name dstoragecore.dll and loads its own first
- [DEC-014](DEC-014-reflex-ships-on-boost-ships-off.md), Reflex ships enabled because the game has none and it costs nothing measurable, boost ships disabled because a thermally capped card has no clocks for it to hold up
- [DEC-013](DEC-013-overtake-front-door-github-mirror.md), the Overtake listing is the mod's front door and the GitHub release carries the same zip as a mirror, both stay, because Overtake needs a login to download and filtered the page once
- [DEC-012](DEC-012-no-ghost-car-mod.md), the ghost car flag does not ship and its branch is gone, on the owner's word, because 0.9.0 records and loads a ghost but has nothing that shows it, the findings stay in the research record
- [DEC-011](DEC-011-no-free-roam-mod.md), the Free Roam unlock does not ship and its branch is gone, on the owner's word, because the 0.9 package stops at the Nürburgring complex, the recipe stays in the research record
- [DEC-010](DEC-010-no-ui-changes-ship.md), the mod carries nothing UI related after the lag hunt, no hook, no switch, no tool, on the owner's word, the findings stay in the research record (superseded by DEC-019-ui-lag-work-reopened)
- [DEC-009](DEC-009-pool-and-staging-sizes-by-card.md), tile_pool_mb and staging_buffer_mb default to auto, picked from the render adapter's dedicated memory at the game's first DXGI factory, instead of the 6 GB numbers (superseded by DEC-022-every-card-gets-a-size-and-the-pick-is-checked-after)
- [DEC-008](DEC-008-frame-latency-left-to-the-game.md), max_frame_latency ships at 0, the game's own swap chain latency stays, the proxy only logs the calls
- [DEC-007](DEC-007-drag-and-drop-install-with-bundled-runtime.md), the zip bundles Microsoft's DirectStorage runtime as dstorage_orig.dll so installing is a plain copy
- [DEC-006](DEC-006-frame-latency-cap-default.md), max_frame_latency=1 shipped on by default, superseded the same day, the cap never took effect (superseded by DEC-008-frame-latency-left-to-the-game)
- [DEC-005](DEC-005-fixed-pool-sizes-by-default.md), ship force_canonical_pool_sizes with tile_pool_mb=1024 as the default instead of the engine's dynamic sizing
- [DEC-004](DEC-004-canonical-pools-off-by-default.md), force_canonical_pool_sizes shipped commented out, superseded by DEC-005 (superseded by DEC-005-fixed-pool-sizes-by-default)
- [DEC-003](DEC-003-staging-buffer-128mb.md), the DirectStorage staging buffer is capped at 128 MB by default
- [DEC-002](DEC-002-flags-by-memory-write.md), engine flags are set by writing FLAGS_ storage found through a code scan, not via the command line
- [DEC-001](DEC-001-dstorage-proxy-as-loader.md), the mod ships as a dstorage.dll proxy next to the game exe
