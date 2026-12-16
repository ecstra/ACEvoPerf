---
name: game-0-10-changes
kind: doc
description: what 0.10 changed for the mod, from the 0.10.1 logs and files and the patch notes
updated: 2026-12-16
links: []
author: ecstra
editor: ecstra
---

# Game 0.10 changes

What 0.10 changed for the mod, verified on 0.10.1 on the reference machine from the game's own logs
and files, except the patch notes section, which is the developers' claim.

0.10 came out on 2026-12-09 and the 0.10.1 hotfix on 2026-12-11. The build is `0.10.1+release.112`,
built 2026-12-11, exe `TimeDateStamp` `0x6B1BDFE2`, Steam app 3058630.

## Fixed natively

- A test on plain 0.10.1 on 2026-12-13 found textures, trackside and digital billboards, missing menu
  icons and crashes on reloading the game, tracks or cars all fixed. Tracks ran fine with no mod.
- The game logs `[DirectStorage] staging buffer 128 MB` with no mod, the cap the old mod applied to
  0.9.1's 1024 MB request. Free roam is native and loads `content\tracks\eifel\eifel.scene`.

## Still wrong in free roam on plain 0.10.1

- Textures blur at random, stutter is frequent and the frame rate runs 15 to 50 fps.
- Everything shifts and pops in, possibly between world sections (a guess).
- Heavy DLSS smearing around the car in chase cam, which blends the car's two antennas into what looks
  like one doubled antenna. It goes away with DLSS off, while motion blur stays on Ultra, and it
  happened on 0.9.1 too.
- No DLSS frame generation on RTX 20 and 30 cards.
- The load took 31.35 s on 2026-12-13 right after the shader caches were cleared and 22.25 s on
  2026-12-12, with the physics scene about 5 to 6 s and terrain collision "streamed around cars, 230
  quadrants". The Nürburgring loads in 23.46 s, or 12.42 s once warm.
- A 22.2 s free roam load on 2026-12-13 broke down as track resources streaming 15.59 s (668 meshes,
  56 textures, 636 instance sets, 1 terrain), the collision world 4.40 s, core world initialise
  4.41 s and the car's body and livery cache 4.69 s, partly in parallel.

## A settings change in a session

- Applying video settings mid session sizes the pools again from what is free at that moment. Turning
  DLSS off logged `remainder 1422 MB -> mesh budget 568 MB`. Starting with DLSS off and turning it on
  logged `remainder 1120 MB -> mesh budget 448 MB` and `texture pool 512 MB (was 1024)`, which looks
  like a 512 MB floor on the texture pool.
- Neither grew back that session. A free roam load right after finished its last profiler line, then
  hung with the frame counter still running until the game was force closed.

## A clean session for comparison

- On 2026-12-13 at 18:22, with the pass through `dstorage.dll`, warm shader caches, no settings change
  in the session, motion blur off and FXAA on, the pools came out at 1118 MB each, a free roam load
  took 26.75 s, and the owner saw 50 to 80 fps in free roam against 15 to 50 before. The pass through
  changes nothing in the game, so the gain is the settings, the caches and the pools at full size,
  in a share no run has measured yet.

## Video memory

- Budget 5226 MB on the 6 GB card. Startup logs `[Tile Pool] sized to 1024 MB`, then a remainder of
  2897 MB gives a 1158 MB mesh budget and a 1158 MB texture pool (was 1024). A later sizing on
  2026-12-12 logged `remainder 2007 MB -> mesh budget 802 MB`. The exe runs the sizing at startup
  and after a video settings change, never at a load, with the same 0.4 factor as 0.9.1 (BUG-002).

## The old mod on 0.10

- With the C++ mod's 0.4 installed every build stamped patch stood down, but its flags still applied,
  and `force_canonical_pool_sizes` forced a 1433 MB mesh budget.
- That run logged 1263 frames over 33 ms in 9 minutes, 3.8 a second in free roam against 0.6 a second
  on the Nürburgring GP, and the frame rate was seen to halve.

## NVIDIA and AMD

- The game ships Streamline 2.14.16 (the patch notes say 2.12), `nvngx_dlss`, `nvngx_dlssg` and
  `nvngx_dlssnr` 310.9.16, and the AMD FidelityFX loader 2.2 with frame generation 4.0 and upscaler 4.1.
- On the RTX 3060 Streamline logs `Disabling DLSS-G since it is not supported on current hardware`
  and ignores `sl.dlss_g` and `sl.dlss_nr`.
- The exe resolves `slDLSSSetOptions`, `slDLSSGSetOptions`, `slDLSSNRSetOptions`,
  `slReflexSetOptions`, `slReflexSleep`, `slPCLSetMarker`, `slSetTagForFrame`, `slSetConstants`,
  `slEvaluateFeature` and others, and never calls `slReflexSetCameraData`. It has a render target
  named `frameGenerationHudless`. Reflex is built in, with Off, On and On+Boost.

## Settings and caches

- `video.videosettings` carries `major_version` 4 and the first launch reset graphics to Medium. The
  old `acevo_settings.py` read and wrote it, and `acevo-tools settings` does the same. The settings
  files doc lists the fields that came and went. The game prints its full video settings as JSON in
  its log at every startup.
- `%USERPROFILE%\Saved Games\ACE\pipeline.library` is the game's pipeline manifest, KSPL version 5, a
  count and 557 eight byte pipeline keys with no driver blobs, 571 by that evening as it grows. `enable_pso_cache` is on by default and
  preloads every pipeline in it at each launch, which held the menu 18.7 to 34.6 s in the logs, and
  29.6 s for 557 pipelines at 18:42 on 2026-12-13. The NVIDIA driver cache files for the game in
  `%LOCALAPPDATA%\NVIDIA\DXCache` end in `b7fc0f20` here, and Windows keeps a folder for the game
  under `%LOCALAPPDATA%\D3DSCache`.
- `[crash] Exception Detected` still fires on first chance exceptions, at startup from NVIDIA's camera overlay.

## The patch notes, the parts that matter here

- The staging buffer follows the DirectStorage spec and chunks large files.
- New texture pool sizing with a safe margin on lower end cards, a streamer hysteresis fix, a
  residency policy that holds back allocations while loading, and big RAM and VRAM savings.
- DLSS moved from NGX to Streamline, with DLSS 4.5, DLSS 5 neural rendering, DLSS and FSR frame
  generation, and Reflex. UI responsiveness and HUD hover stutter fixes.
- Chase camera improvements, a motion blur rewrite, wind animation excluded from the velocity pass,
  KSMSAA in place of filmic AA, and stable LOD in place of static LOD.

Sources are the 0.10.1 game logs and files and the 0.10 patch notes.

