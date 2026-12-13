---
name: proxy-load-order
kind: doc
description: how the game loads dstorage.dll as a forwarder to dstoragecore.dll, what the old proxy wrapped and when each part ran, with the 0.10.1 timing
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
---

# Proxy load order

Most of this was learned on 0.9.1, so each fact needs rechecking on 0.10 unless it sits under the
0.10.1 heading at the end.

## How the proxy gets in

- The game's exe imports `DStorageGetFactory` from `dstorage.dll` in its own folder, so the Windows
  loader maps a `dstorage.dll` placed there before the game's entry point runs, and its `DllMain`
  runs during process start.
- `dstorage.dll` holds no runtime. Each of its four exports (`DStorageGetFactory`,
  `DStorageSetConfiguration`, `DStorageSetConfiguration1`, `DStorageCreateCompressionCodec`)
  resolves a matching `...Core` export of `dstoragecore.dll` and tail jumps to it with the arguments
  untouched. Plain `DStorageSetConfiguration` first widens the older struct by one field.
- The forwarder looks for the core in System32 first, where Windows 11 ships none, then in the exe's
  folder, where the game keeps its own copy (1.2.3 on 0.9.1).
- The exe also names `dstoragecore.dll` itself and loads it during startup, about three seconds
  before it calls any proxy export. Windows treats a module's base name as its identity, so a second
  `dstoragecore.dll` loaded later by full path silently hands back the game's copy.
- Nothing checks the forwarder against the core. A mismatched pair returns `S_OK` and runs the old
  code. Only the `DStorageSDKVersion` read back off the loaded core says which runtime really runs.
- A game update that ships its own `dstorage.dll` replaces the proxy. The 0.9.1 update did not.

## What the old proxy wrapped

- Its own DirectStorage core, shipped as `acevo_dstoragecore.dll` so the name was free, called
  through `DStorageGetFactoryCore`, `DStorageSetConfigurationCore` and
  `DStorageCreateCompressionCodecCore`, with the game's own core as the fallback. Those three exports
  are undocumented and their signatures came from the forwarder's disassembly.
- A factory wrapper (`IDStorageFactory`) that capped `SetStagingBufferSize` and logged queues and
  files, and a queue wrapper (`IDStorageQueue2`) that counted requests and sent package reads to
  loose files. It declined `IDStorageQueue3`, which the game never asked for.
- The exe's imports of `CreateDXGIFactory1` and `CreateDXGIFactory2`, then the factory's swap chain
  creation, then `Present` and `Present1`. Those slots sit in a vtable inside dxgi.dll that the whole
  process shares, so the hooks fire for every swap chain anyone makes.
- The file functions in the import tables of every loaded module except kernel32, kernelbase and
  ntdll, for the package override layer.
- The exe's import of Cohtml's `Library::Initialize`, followed on to the UI system and its views.
- Byte patches in the exe and in Cohtml, each written only when the module's stamp, size and hashed
  code regions matched the build they were read from.

## When it runs

1. `DllMain` attach. Read the ini, open the log, apply process tweaks, scan the exe for engine flags
   and write them, hook the DXGI factory imports, install the file and UI hooks. The flag scan alone
   took 78 to 200 ms inside `DllMain`.
2. The game's first `DStorageGetFactory`. Load the core, call `DStorageSetConfiguration1` (the runtime
   refuses it once any factory exists), create the factory and apply the staging size. Then write the
   flags a second time in case a static initialiser reset one.
3. The game creates its queues and then its DXGI factory, which is where the old proxy read the
   card's memory. The engine sized its tile pool 7 to 68 ms before it created the swap chain, so
   anything that changes pool sizes has to land before that.

## Seen on 0.10.1

- On 2026-12-12 the proxy's log started at `14:42:30.312` and the game's own log at `14:42:30.553`.
  So the proxy loads before the game writes anything and before the game initialises NVIDIA
  Streamline.
- With the old 0.4 proxy installed on 0.10, every build stamped patch stood down while the flag scan
  still found and wrote its flags, so loading, forwarding and the attach time work still happen.

Sources are the C++ mod's brain, `docs/foundation/proxy-architecture.md`,
`memory/dstorage-dll-is-only-a-forwarder.md`, `docs/research/directstorage-1-3-2026-09-12.md`,
`decisions/DEC-001-dstorage-proxy-as-loader.md` and
`decisions/DEC-015-bundled-directstorage-core-loaded-first.md`.

