---
name: where-the-game-keeps-its-files
kind: doc
description: the game's install, package, settings, logs and caches, with no personal path, and how acevo-tools reads them
updated: 2026-12-17
links: [docs/ops/measuring.md, docs/systems/settings-files.md]
author: ecstra
editor: ecstra
---

Facts a session needs about the game's install, its package, its settings and its caches, checked on the 0.10.1 install on 2026-12-13 unless a line says 0.9.x. No path here names a user, an account or a computer. `<Steam library>` is the Steam library folder that holds the game, `%USERPROFILE%` and `%LOCALAPPDATA%` are the Windows variables, `<account id>` is a Steam account id and `<guid>` a profile id. Code, scripts and docs never write the game folder in. They read `ACEVO_GAME_DIR` or take an option.

## Steam

- The app id is 3058630, its name `Assetto Corsa EVO` and its install folder `Assetto Corsa EVO`.
- The game folder is `<Steam library>\steamapps\common\Assetto Corsa EVO`.
- Steam's manifest is `<Steam library>\steamapps\appmanifest_3058630.acf`. Its `buildid` is Steam's own build number, 27315482 for 0.10.1 and 27449094 for 0.10.2, not the game's build string. The install takes about 106 GB.
- Steam keeps a shader cache for the app in `<Steam library>\steamapps\shadercache\3058630\`, with the folders `nvidiav1`, `fozpipelinesv6`, `fozmediav1` and `DXVK_state_cache`.
- Verifying the game's files in Steam puts the game's own `dstorage.dll` back, which is how the mod is uninstalled. A game update that ships a `dstorage.dll` replaces the mod. The 0.9.1 update did not.
- Under Proton the user data sits inside the prefix, at `<Steam library>/steamapps/compatdata/3058630/pfx/drive_c/users/steamuser/Saved Games/ACE`, going by Proton's usual layout. Not checked on a Linux machine.

## The game folder

The folder is flat, with no subfolders.

| File | What it is | On 0.10.1 |
|---|---|---|
| `AssettoCorsaEVO.exe` | the game, Direct3D 12 only | 112.5 MB, build `0.10.1+release.112`, stamp `0x6B1BDFE2`. On 0.10.2, 112.7 MB, build `0.10.2+release.122`, stamp `0x6B22C5E3` |
| `content.kspkg` | every asset in one package | 98.2 GiB |
| `dstorage.dll` | Microsoft's DirectStorage forwarder, the file the mod replaces | 1.2.3, file version 1.2.2407.1501, 206,880 bytes |
| `dstoragecore.dll` | the DirectStorage runtime, which the exe loads by name | 1.2.3 |
| `dxcompiler.dll` | Microsoft's shader compiler, which the exe uses through `DxcCreateInstance` only to read the layout of its embedded shaders, never to compile | 10.0.19041.685 |
| `sl.interposer.dll`, `sl.common.dll`, `sl.dlss.dll`, `sl.dlss_g.dll`, `sl.dlss_nr.dll`, `sl.reflex.dll`, `sl.pcl.dll` | NVIDIA Streamline | 2.14.16 |
| `nvngx_dlss.dll`, `nvngx_dlssg.dll`, `nvngx_dlssnr.dll` | DLSS, DLSS frame generation, neural rendering | 310.9.16 |
| `amd_fidelityfx_loader_dx12.dll`, `amd_fidelityfx_upscaler_dx12.dll`, `amd_fidelityfx_framegeneration_dx12.dll` | AMD FidelityFX through ffx-api | loader 2.2, frame generation 4.0, upscaler 4.1 |
| `cohtml.WindowsDesktop.dll`, `RenoirCore.WindowsDesktop.dll`, `HttpServer.WindowsDesktop.dll` | Coherent Gameface, the UI | 1.61.0.3 |
| `v8.dll`, `v8_libbase.dll`, `v8_libplatform.dll`, `v8_zlib.dll` | V8 for the UI's scripts | 9.4.146 on 0.9.1 |
| `fmod.dll`, `fmodstudio.dll`, `fmod_gain.dll`, `fmod_distance_filter.dll`, `resonanceaudio.dll` | audio | |
| `libcrypto-3-x64.dll`, `libssl-3-x64.dll` | OpenSSL 3 | |
| `steam_api64.dll` | Steam | |
| `OptickCore.dll`, `WinPixEventRuntime.dll` | profiler runtimes the 0.9.0 exe did not reference, only DirectStorage's core names PIX | PIX 1.0.240308001 |
| `evo.ico` | the icon | |

### The exe

- Earlier builds were `0.9.0+release.48`, stamp `0x6A8D8C54`, and `0.9.1+release.6`, an exe of 2026-09-07.
- It imports `DStorageGetFactory` from the `dstorage.dll` in its own folder, so Windows maps that file before the game's own code runs. It also imports `CreateDXGIFactory1` and `CreateDXGIFactory2`, Cohtml's `Library::Initialize`, `DxcCreateInstance`, `XINPUT1_4.dll`, `DINPUT8.dll`, `HID.DLL` and `VCOMP140.DLL`, Microsoft's OpenMP runtime. `dxgi.dll` and `d3d12.dll` come from System32.
- As read on 0.9.0, it is Kunos' own engine with the D3D12 memory allocator, the protobuf 3.11 runtime for every data format, gflags for engine switches, FMOD Studio and an ODE physics core, with zlib 1.3.1 and LZ4 linked in.
- It is unpacked, with ASLR on, no control flow guard, full RTTI and full protobuf descriptors. It is linked incrementally, so nearly every call goes through a five byte jump thunk. No anti cheat or integrity check was found. The online backend validates content SHA tables.
- A release build reads only a whitelist of single dash switches from its command line, 14 on 0.9.1, among them `-no_intro`, `-dx12_dred`, `-direct`, `-freeroaming_psw`, `-log_file=<path>`, `-log_off`, `-vr`, `-url`, `-log_info=<logger>` and `-log_debug=<logger>`. Logger names are case sensitive. gflags written as `--name=value` do nothing.
- It declares 216 engine flags on 0.9.0 and 245 on 0.10.1.

### Files mods add

- The C++ mod added `dstorage.dll` (its proxy), `acevo_dstoragecore.dll` (DirectStorage 1.3.0) with Microsoft's licence and notices, `acevo_perf.ini`, `README.txt`, `acevo_perf.log`, the CSVs `acevo_perf_timeline.csv`, `acevo_perf_frames.csv`, `acevo_perf_streaming.csv`, `acevo_perf_load_samples.csv` and `acevo_perf_memory.csv` when switched on, the generated `acevo_bigscreen.texture` and `acevo_uicomponents.css`, the `acevo_mods\` override folder, and up to 0.4 `dstorage_orig.dll`. Uninstalling it meant deleting `dstorage.dll`, every `acevo_` file and `dstorage_orig.dll`, then verifying the files in Steam.
- This repository's builds write only `acevo_perf.log` into the game folder, and move the last launch's to `acevo_perf.previous.log`. A development build keeps its CSVs, its exception lines and its experiment file under `%LOCALAPPDATA%\ACEvoPerf\`, as the measuring doc says. Every build keeps there `unsupported_versions.txt`, the exe stamps of game builds it told the player it does not support, as the game logs doc says.

## The content package

- `content.kspkg` is one file. Data comes first, then the table of contents in the last 64 MB, at `size - 0x4000000`. Older builds used 32 MB, and the public extractors still read 32 MB and find nothing.
- The table is 262,144 slots of 256 bytes, sorted by hash, unused slots all zero, and ciphered like an entry. On 0.10.1 151,838 slots are used, 145,968 files and 5,870 directories, against 122,398 on 0.9.0. `acevo-tools pkg info` prints the count, the first check after a game update.
- A slot holds `path[0xE4]` in UTF-8, NUL padded, then a u16 of flags at 0xE4 (bit 0 a directory, bit 8 XOR ciphered), a u16 path length at 0xE6, then a u64 hash, a u64 size and a u64 offset, all little endian.
- The hash is FNV-1a 64 over the path encoded as UTF-16LE, offset basis `0xcbf29ce484222325`, prime `0x100000001b3`, over the path as stored, with backslashes.
- The cipher is XOR with the 8 byte key `C1 35 11 7D A9 21 97 9F`. Byte `i` of an entry is XORed with `key[i mod 8]`, so the phase restarts at every entry. The table starts on an 8 byte boundary, so for the table the entry and file offsets agree.
- The package itself compresses nothing. On 0.10.1 98,997 files are ciphered and 46,971 are plain. Every `.texturemips` file is plain, so DirectStorage can copy its tiles straight into video memory. Meshes, animations, scenes, materials, audio banks and UI files are ciphered.
- The roots on 0.10.1 are `content` with 148,300 entries, `editor` 2,303, `uiresources` 1,057 (the Gameface UI), `system` 138, `serverconfig` 38 and `cfg` 2.
- Assets are protobuf messages whose schemas sit in the exe. A texture is a `.texture` header holding a `TextureMetadata` message beside a `.texturemips` payload of 64 KB tiles in BC1, BC3, BC4, BC5, BC6H or BC7. The header's fields are width 1, height 2, mipLevels 3, format 4, depthOrArraySize 6, isCubemap 7, isVolume 8, sourceImages 10, conversionSettings 11 and tilingInfo 12. tilingInfo holds the tile width, height and depth in texels (1 to 3), packed per subresource tile offsets (4) and counts (5), and a packed per tile row pitch (7). The engine reads only as many tiling entries as mipLevels says.
- Some assets compress inside themselves. A `.dynamictrackpresetcompressed` file holds a zlib blob per tile. Audio is FMOD `.bank` files, the biggest about 96 MB.
- On 0.9.1 the engine read the table at startup through the C runtime, in 4 KB `ReadFile` calls, never through DirectStorage. Everything else went through DirectStorage, one whole entry per request on the file to memory queue, or tiles straight into the tile pool.
- Paths worth knowing on 0.10.1 are `content\tracks\eifel\eifel.scene` (free roam, 51.6 MB), `content\tracks\eifel\eifel.terrainnew`, `content\tracks\common_assets\overrides\eifel.graphicsoverride` (ships empty), the trackside screen flipbook `content\tracks\common_assets\textures\flipbooks\led_evo_4096_64f`, the dynamic track presets under `content\tracks\<track>\dynamic_track\`, and the UI under `uiresources`.
- Community tooling says the game reads a `content\` folder next to the exe when `content.kspkg` is absent. That was never verified. Repacking by appending data and writing the table again at the new end works in principle and was never used.

## User data

`%USERPROFILE%\Saved Games\ACE\` holds the following on 0.10.1.

| File | Message | Notes |
|---|---|---|
| `video.videosettings` | `VideoSettings` | checked, the one `acevo-tools settings` edits by default |
| `vr.videosettings` | not checked | VR video settings |
| `audio.audiosettings` | `AudioSettingsData` by name | |
| `input_devices.inputdeviceconfiguration` | `InputDeviceConfiguration` by name | controller buttons |
| `input_keyboard.keyboardinputconfiguration` | `KeyboardInputConfiguration` by name | |
| `input_settings.inputsettings` | `InputSettings` by name | linearity and the other input values |
| `ui_storage.uistorage` | `UIStorage` by name | |
| `account.printabledriveraccount` | `PrintableDriverAccount` by name | the driver account |
| `CarCameras.carcamerausersettings` | `CarCameraUserSettings` by name | |
| `CarMirrors.carmirrorsusersettings` | `CarMirrorsUserSettings` by name | |
| `local.replaysettings` | `ReplaySettings` by name | |
| `guid_map.carhashguid` | `CarHashGUIDData` by name | |
| `last_season.seasondefinition` | `SeasonDefinition` by name | with a JSON copy beside it |
| `showroom_N.showroom` | `ShowroomData` by name | |
| `pipeline.library` | not protobuf | the pipeline manifest, under caches below |

- The folders are `Logs\`, `crashdumps\`, `ProfileData\<guid>\` (profile, personal settings, garage, saved cars and `custom_ffb_gain.txt`), `GameModes\`, `Replay\`, `Results\`, `Car Setups\`, `SavedCars\`, `AssistSettings\`, `MoTec\`, and `mods\`, the official car mod folder since 0.8.1, made once it is used. A dedicated server keeps `Saved Games\ACE-Server\mods`.
- A fresh account that keeps graphics and controls is every file deleted except `video.videosettings` and the three input files.
- `crashdumps\dump-<build>-<date and time>.dmp` comes from the game's own crash handler, `CrashGuard.cpp` with the flags `dumplevel` (2) and `veh_crashdumps`. A 0.9.1 dump was 116 MB.
- The 0.9.0 ghost car flag wrote `GhostCar\ACEVO__<car>_<layout>.ghost`.
- `acevo-tools settings` leaves `<file>.bak-YYYYmmdd-HHMMSS` copies beside the files it writes or restores, named as the old settings tool named them.

## The settings format

- Each settings file is one bare protobuf message with no wrapper or header.
- The schema is compiled into the exe as serialized `FileDescriptorProto` blobs. On 0.10.1 there are 93, all proto3 apart from Google's own `descriptor.proto`, which `Options.proto` builds on for custom options. They also depend on Google's `any.proto`, `timestamp.proto` and `source_context.proto`. 0.9.0 had 92 files and 1,629 messages.
- `VideoSettings` lives in `Renderer.proto`. proto3 gives plain fields no presence, so an unset field reads as zero, which is an enum's first value. That is how `staticLevelOfDetail` sat at Low for everyone on 0.9.x while the menu showed High beside it.
- On 0.10.1 `video.videosettings` carries `major_version` 4, and the first 0.10 launch reset graphics to Medium. The fields added and removed are in the settings files doc.
- The game prints its live video settings as JSON in its log at every startup.
- The game must be closed before a settings file is edited.
- Scene overrides, `.graphicsoverride` files holding a `GraphicsSettingsOverride` and named from `SceneGraphicsSettings`, live in the package and can override anti aliasing, shadows, LOD, clouds, exposure and the sun's position.

## Logs

- The game writes `%USERPROFILE%\Saved Games\ACE\Logs\log-YYMMDD-HHMMSS.txt`, one per launch. Its websocket lines carry `<account id>`, so a game log is never committed or published as it is. On 0.9.1 the files began with NUL bytes, so `grep` needs `-a`. The lines that matter are in the game logs doc.
- `[crash] Exception Detected` with a stack is logged for every first chance exception in the process, even one a handler then catches.
- The mod's own log goes in the game folder, as above, scrubbed of the player's names and folders. How it reads is in the game logs doc.

## Pipeline and shader caches

- `%USERPROFILE%\Saved Games\ACE\pipeline.library` is the game's own. On 0.10.1 it is a manifest with a 16 byte header, the ASCII magic `KSPL`, a u32 version of 5, a u32 count and four zero bytes, then the count's worth of 8 byte pipeline keys. It held 571 keys in 4,584 bytes on the evening of 2026-12-13 and 557 earlier that day, so it grows as new pipelines are met. `enable_pso_cache`, on by default on 0.10.1, preloads every key at startup.
- On 0.9.1 the same flag was off by default, and with it on the file held compiled pipeline blobs, 26 to 31 MB, written at exit.
- The file lives outside the game folder, so it survives game updates and mod uninstalls.
- NVIDIA's driver cache is `%LOCALAPPDATA%\NVIDIA\DXCache\*.nvph`. The files of one program share the last 8 hex digits of their names, so the game's are the ones written during a launch. One of them is a 256 MB file.
- Windows keeps its D3D shader cache in `%LOCALAPPDATA%\D3DSCache\<hash>\*.dxcache`, one folder per program, named by a hash.
- AMD's driver cache is `%LOCALAPPDATA%\AMD\DxCache`.
- Steam's own cache for the app is under `shadercache\3058630`, as above.
- Caches are cleared with the game closed. A free roam load took 31.35 s right after the shader caches were cleared, against 22 to 27 s warm.

## How acevo-tools reads the game

`acevo-tools` is this repository's command line program for working on the mod, never shipped with it. `cargo build -p acevo-tools --release --locked` builds `target\release\acevo-tools.exe`, and every command takes the game folder from `--game` or `ACEVO_GAME_DIR`. The commands are listed in its usage text, and the ones that read the exe or a hung game are in the doc on reading the game's code and memory.

- **Package:** `pkg` reads the last 64 MB of `content.kspkg`, XORs it with the key from offset 0, and parses 256 byte slots until the zero tail. It takes the first slot as proof of the layout when it reads and lies inside the file, and falls back to 32 MB otherwise. An entry is read in 8 MB chunks and XORed with the phase of its position inside the entry. A glob matches as Python's `fnmatch` does on Windows, letter case ignored, `/` taken as `\` and `[...]` classes included.
- **Schema:** `settings` reads the whole exe and finds each descriptor by its first field, the file name ending in `.proto`, with the byte pattern `\x0a[\x01-\x7f]([\x20-\x7e]{3,120}?\.proto)[\x12\x1a\x22\x2a\x32]` the old `protodesc.py` used. It cuts each one where its fields stop parsing, field numbers up to 12 and wire types 0 and 2 only, and reads it as a `FileDescriptorProto` by hand, with no protobuf package. A byte run that only looked like a descriptor is left out, and a file found twice counts once.
- **Settings:** `settings show` prints a file as protobuf text format, `VideoSettings` unless `--message` names another. `set PATH=VALUE` changes a field by its dotted path and keeps every other field's bytes as they were. Every write and restore first copies the file to a timestamped backup, and both refuse while the game runs.
- **Textures:** `texture` reads a `.texture` header straight from the package, prints it as `texture_mips.py show` did, then the 64 KB tiles each mip takes in the tile pool.

## The old Python tools

The C++ mod's tools lived in `tools/` of its repository, needed Python 3.10 or newer, and used Google's `protobuf` for the settings tool and its schema library. They stay in the ACEvoPerf repository's history under the `v0.4` tags. `acevo-tools` replaces them and the session scripts of this rewrite, and its answers matched theirs on the real game files. The game itself was built against the protobuf 3.11 C++ runtime, as read on 0.9.0.

- **kspkg.py:** became `acevo-tools pkg`, with the same commands and output.
- **texture_mips.py:** became `acevo-tools texture`. Its cutting of the mip chain, a 0.9.1 fix that 0.10 made unneeded, was left out.
- **acevo_settings.py and protodesc.py:** became `acevo-tools settings`. The old named profiles were left out on purpose, since a menu setting is the player's own choice.
- **gamedir.py:** became the `--game` option and `ACEVO_GAME_DIR`, read by every command.
- **telemetry_report.py:** summarised the C++ mod's own CSVs, which the rewrite does not write. `acevo-tools frames` sums up this repository's session files instead.
- **session scripts:** `str_refs.py`, `rip_refs.py`, `callers.py`, `pe_rtti.py`, the flags scan and `flag_refs.py` became the `exe` commands, `pm_analyse.py` became `frames`, and `hang-read.ps1` became `hang`.
- **data files:** `gflags_full.tsv` listed every 0.9.0 engine flag with its source file, name, type, default and help, and `acevo-tools exe flags` now prints that table from the player's own exe. `proto_schema.txt` was a text dump of the 0.9.0 schema, which `settings show` no longer needs since it reads the schema straight from the exe. `acevo_frames.wprp` was a lean Windows Performance Recorder profile for frame stalls. All three live on only in the repository's history.

Sources are the C++ mod's notes and tools in the ACEvoPerf repository's history as of 2026-12-04, this repository's notes, and a read only check of the 0.10.1 install on 2026-12-13, the Steam manifest, the game folder's file versions, the package's table through the old `kspkg.py info` and the exe's descriptors through the old `protodesc.py`.

