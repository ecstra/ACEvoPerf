---
name: lighter-content-through-the-package
kind: doc
description: how the mod could hand the engine lighter versions of its own meshes and materials, the free roam forests first, built on the player's machine, from the 2026-12-16 research
updated: 2026-12-16
links: [docs/systems/content-package.md, docs/systems/package-override-layer.md, docs/research/replacing-render-steps.md]
author: ecstra
editor: ecstra
---

# Lighter content through the package

From a research pass on 2026-12-16 that decoded the 0.10.1 package with the exe's own schema, with no launch. The answer is that the engine can be handed lighter versions of its own meshes and materials, and it already has most of the pieces. A lighter forest is mostly edited fields and small meshes, built on the player's machine. The frame time it saves is unknown until the forest's cost is timed, as `docs/research/replacing-render-steps.md` says. Lighter textures save memory, not frame time.

## Seen in the files

- **Formats.** Every asset is a protobuf message whose schema is in the exe. 26 meshes re-encoded came back byte for byte the same, and materials came back equal with their map fields in another order.
- **Load route.** All 46,971 `.texturemips` files, 81 GB, are stored plain. Meshes, 24,850 files and 13.6 GB, materials, scenes and terrain are ciphered, as `docs/systems/content-package.md` says. Which of these reach the game through DirectStorage and which through plain reads was proven only on 0.9.1. The `dx12_direct_storage` flag can switch the game to buffered reads, so a content override catches both routes, as `docs/systems/package-override-layer.md` describes for the C++ mod.
- **Forests.** The forest trees are not placed in scene files. `eifel.terrainnew` spawns them from the terrain's forest classes, 7 to 24 m apart, using 14 tree meshes of spruce, aspen, maple and beech. `eifel.scene` places only about 1,600 roadside beeches.
- **Tree LODs.** LOD0 is 7k to 22k triangles, and LOD2 is 1.6k to 5.2k from 50 to 90 m. LOD3 is the billboard, from 200 to 350 m out to 2,850 to 5,000 m. It uses the `CrossImpostor` material type, 3 crossed rectangles with a picture of 6 views, 16 to 39 triangles, alpha to coverage. Far shadows are on. Near shadows use LOD2 or a 905 triangle shadow proxy. That `shadowLod` counts from 1 is an inference.
- **Impostors the engine already has.** The exe has an `Impostor` material type with `VSImpostor` and `VSImpostorInstanced`. Two shipped trees, `maple_red_custom_3` and `pine_aleppo_custom_1`, use a 4 triangle camera facing quad with it, and a test birch uses a 4 view variant with `NumMaps 4`.
- **Shading rate per material.** The `shadingRate` field, 1x1 to 4x4, is set on 32 particle materials, so the engine takes a coarser rate per material.
- **Grass is already lean.** Tundra grass draws its 4,143 triangle LOD0 only within 3 m, switches to camera facing cards from 35 m and thins its density to 0.2.
- **No welding gain.** Vertices are stored per triangle corner and 96 to 100 percent of them carry unique attributes, so merging duplicates saves nothing.
- **Terrain.** 22.5 of its 24.8 GB are 230 splatmaps of 98 MB each, uncompressed 32 bit with every bit in use, so they cannot be packed smaller without shader work.

## Ranked

1. **Forest LOD and shadow edits.** Pull the billboard in, say from 350 to 150 m, point the LOD1 and LOD2 shadows at the billboard, turn far shadows off per species and optionally widen the tree spacing. These are field edits on 14 meshes and one terrain file, drawn by the engine's own paths, so stability risk is low. The look gets flatter trees nearer, coarser shadows and a thinner forest if the spacing changes. The menu offers only a global LOD scale and a tree view distance.
2. **Coarser shading on the billboards.** Set 2x2 on the 14 `CrossImpostor` materials, one field each, if the engine honours it outside particles, which is unproven. Leaf edges get blockier at distance. vkd3d-proton supports variable rate shading.
3. **Trimmed billboard planes.** Cut each rectangle to the outline of its picture's alpha with the same textures, which changes nothing in the look. Kunos already trims its forest edge cards to 45 triangles each, and Persson measured over 30 percent of fill saved by bounding box trimming alone.
4. **One camera facing quad per tree** with the engine's 4 view `Impostor` material, so 3 overlapping layers per tree become 1. The 4 views can be cut from the existing 6 view picture by copying compressed blocks with no re-encode, or rendered fresh from LOD0. The 4 view path appears only in a test folder and may not render, and views may snap or light differently.
5. **Textures.** Dropping the top mip needs only a tile slice and a header rewrite and frees pool room, 72 MB per splatmap tile, which helps the blur on 4 to 6 GB cards. It saves about no frame time, since the GPU already samples small mips at distance.
6. **True octahedral impostors** in the manner of Ryan Brucks need a new shader, which is exe level work tied to one build, and would look better than lead 4 without running faster.

## Building on the player's machine

- Nothing derived from the game's content ships in the mod's zip. It is built on the player's machine from their own install, as Skyrim's DynDOLOD and TexGen render tree billboards from the player's game.
- Leads 1 to 4 read about 100 MB of entries and do field edits, outline fitting and block copies, an estimated few seconds. Rendering fresh views from LOD0 needs a GPU renderer, an estimated tens of seconds.
- The cache lives outside the game folder, keyed by each source entry's hash, the exe stamp and the builder's version. After an update the builder hashes the sources again and rebuilds what changed. It checks each source's shape, such as its LOD count and material type, and skips a mismatch with one log line. An unknown build stands down.
- Content edits never touch the graphics API, so Proton sees the same data.

## Online

The game's backend checks content hashes. The C++ mod joined one public server with served files, which is one data point, so multiplayer with edited content is checked before any of this ships.

## What the web says

- Horizon Zero Dawn draws distant trees as flat pictures. No millisecond numbers turned up for Horizon, Ghost of Tsushima, Forza Horizon 5 or Flight Simulator.
- Forza Horizon 6 bakes its distant forest impostors with Simplygon, with no numbers given.
- Simplygon's vegetation guide says to reduce near LODs, use billboards far away and avoid remeshing foliage.
- Unreal Engine 5.7 turns far trees into voxels, and one uncontrolled test went from 62 to 119 fps with 77,376 trees.

## Where evidence is thin

- Nothing has measured the forest's share of the 6.6 ms free roam gap.
- The override layer and the read path through the package's table are unproven on 0.10.1.
- Whether the shading rate field works outside particles is unknown.

## Sources

- Billboard trimming, humus.name/index.php?ID=266
- Horizon Zero Dawn's trees, kotaku.com/1794391124
- Forza Horizon 6 with Simplygon, simplygon.com/blog/f2a10dde-4ca7-44e1-9ee3-eaa8286f4d4e
- Simplygon's vegetation guide, developer.microsoft.com/en-us/games/articles/2026/01/how-to-optimize-vegetation-with-simplygon/
- Unreal 5.7 voxel foliage, 80.lv/articles/get-a-glimpse-of-nanite-foliage-with-voxel-representation-in-ue5-7
- DynDOLOD, nexusmods.com/skyrimspecialedition/mods/54565
