---
name: settings-files
kind: doc
description: where user data lives, settings files as bare protobuf with the schema in the exe, and the fields 0.10.1 added and removed
updated: 2026-12-16
links: []
author: ecstra
editor: ecstra
---

# Settings files

Most of this was learned on 0.9.1, so each fact needs rechecking on 0.10 unless it sits under the
0.10.1 heading at the end.

## Where user data lives

- `%USERPROFILE%\Saved Games\ACE\` holds `video.videosettings`, `audio.audiosettings`,
  `ui_storage.uistorage`, `GameModes\`, `Logs\`, `Replay\` and `mods\`, the official car mod folder
  since 0.8.1. A server keeps its own under `Saved Games\ACE-Server\mods`.
- Controls are three files in the root, `input_devices.inputdeviceconfiguration` (controller
  buttons), `input_keyboard.keyboardinputconfiguration` and `input_settings.inputsettings`
  (linearity and the other input values).
- The driver account is `account.printabledriveraccount`, and the profile, garage and saved cars sit
  under `ProfileData\<guid>\`.
- `pipeline.library` is the game's pipeline cache.
- Deleting everything except `video.videosettings` and the three input files gives a fresh account
  that keeps graphics and controls.

## Format

- Each settings file is a bare protobuf message with no wrapper. `video.videosettings` parses as
  `VideoSettings`.
- The schema is embedded in the exe as serialized `FileDescriptorProto` blobs.
  `acevo-tools settings` finds each one by its `.proto` name field and cuts it where its fields stop
  parsing, as the old `protodesc.py` did.
- `acevo-tools settings show`, `set` and `restore` read and write any settings file with that
  schema, pulled from the exe at run time, and back the file up before every write and restore. The
  game must be closed first, and the tool refuses to write while it runs. How it reads them is in
  the doc on where the game keeps its files.
- Scene overrides (`.graphicsoverride` files referenced from `SceneGraphicsSettings`) let a scene
  override AA, shadows, LOD, clouds, exposure and sun position. They live inside the package.

## Fields that mattered on 0.9.1

- `graphics.textureQuality` and `graphics.texturePoolSize`. The menu hides the pool size, and unset
  means Low, 1433 MB. On 0.10.2 the game sets it by the card's budget at each start, as the page on
  DirectStorage and video memory says.
- `graphics.levelOfDetail.staticLevelOfDetail`, which the menu never wrote, so it sat at Low for
  everyone. The experimental static LOD fixed pop in and halved the frame rate.
- `graphics.upscaling.mode` and `dlss_preset`. Ultra Quality rendered 1443 by 812 for 1080p.
- `display.frame_rate_limit` with its gameplay, occluded and menu limits.

## Seen on 0.10.1

- `video.videosettings` now carries `major_version` 4. The first 0.10 launch reset graphics to Medium.
- Removed: `antialising.filmicAntialiasing`, `levelOfDetail.staticLevelOfDetail` and
  `experimentalStaticLevelOfDetail`, `shadow.simShadowQuality` and `experimentalSimShadow`,
  `upscaling.fsr3_preset` and `fsr3_custom_val`.
- New: `antialising.ksmsaa`, `levelOfDetail.stableLodQuality`, `stableLodDistance` and
  `experimentalStableLod`, a `viewDistance` block (overall, object, tree, vegetation, crowd, shadow
  and mirror distances, with low, medium, high and ultra presets), `reflex`, `frame_generation`
  (mode, multiplier), `neural_rendering`, `rain.quality`, `textureSharpness`, `photoLook`,
  `shadow.vehicleShadowQuality` and `stableShadowCascades`, `mirror.disable_smoothing`,
  `upscaling.fsr_preset` and VR quad views.
- `acevo-tools settings` reads and writes the 0.10 file with the schema it pulls from the 0.10 exe,
  giving the same output and bytes as the old `acevo_settings.py`.
- The game prints its full video settings as JSON in its log at every startup, the easiest way to see
  the live values.
- Post processing presets in the 0.10 package are the folders `natural1`, `natural1_cold`,
  `natural1_legacy`, `natural2`, `natural3`, `natural_5`, `natural6`, `natural8`, `clean`, `flat`,
  `washed` and `tv1` to `tv7`.
- Shader caches: `pipeline.library` is the game's pipeline manifest, a count and 8 byte pipeline
  keys, 557 on the morning of 2026-12-13 and 571 that evening, so it grows as pipelines are met.
  `enable_pso_cache` is on by default on 0.10.1 and compiles every one of them at startup. The NVIDIA driver cache files for the game in
  `%LOCALAPPDATA%\NVIDIA\DXCache` all end in the same 8 hex digits (`b7fc0f20` on the reference
  machine), and Windows keeps a D3D cache folder for the game under `%LOCALAPPDATA%\D3DSCache`.

Sources are the C++ mod's brain, `docs/systems/settings-files.md` and
`bugs/BUG-006-distant-objects-pop-in.md`, plus its old `tools/acevo_settings.py` and
`tools/protodesc.py`.

