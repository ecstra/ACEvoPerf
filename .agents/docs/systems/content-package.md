---
name: content-package
kind: doc
description: the content.kspkg layout, its 64 MB table, slot format, hash and XOR key, which still read on 0.10.1
updated: 2026-12-16
links: []
author: ecstra
editor: ecstra
---

# Content package

This was learned on 0.9.0 and 0.9.1, so each fact needs rechecking on 0.10, though the table layout
already holds on 0.10.1.

## Layout

- One file, `content.kspkg`, 64.3 GiB on 0.9.0. Data first, then the table of contents in the last
  64 MB, at `size - 0x4000000`.
- The table is 262,144 slots of 256 bytes, sorted by hash, with unused slots all zero. 122,398 were
  used on 0.9.0, 117,470 files and 4,928 directories.
- Slot layout: `path[0xE4]` (UTF-8, NUL padded), `u16 flags` at 0xE4 (bit 0 directory, bit 8 XOR
  ciphered), `u16 pathlen` at 0xE6, then `u64 hash`, `u64 size` and `u64 offset`.
- Hash: FNV-1a 64 over the path encoded as UTF-16LE, offset basis `0xcbf29ce484222325`, prime
  `0x100000001b3`.
- Cipher: XOR with the 8 byte key `C1 35 11 7D A9 21 97 9F`, byte `i` of an entry XORed with
  `key[i mod 8]`, so the phase restarts at every entry. The table itself is ciphered too and starts
  on an 8 byte boundary, so for the table the entry and absolute offsets agree.
- All 38,783 `.texturemips` files, about 50 GB, are stored plain so DirectStorage can copy tiles
  straight into GPU memory. Meshes, animations, scenes, materials, audio banks and UI files are
  ciphered.
- Roots are `content`, `editor`, `uiresources` (the Gameface UI), `system`, `serverconfig` and `cfg`.
- Asset files are protobuf messages whose schemas are embedded in the exe, 92 files and 1,629
  messages on 0.9.0. Textures are 64 KB tiled resources (`TextureMetadata.TilingInfo`) in BC1, BC3,
  BC4, BC5, BC6H and BC7.

## How the game reads it

- At startup the engine reads the table through the C runtime in 4 KB `ReadFile` calls, never through
  DirectStorage, and reads a few other entries the same way.
- Everything else goes through DirectStorage, one whole entry per request, with offset and size
  straight from the table.
- Clearing bit 8 of a slot makes the engine take the data as is, which is how the old override layer
  served plain loose files.

## Community tools

- The public extractors (ntpopgetdope/ace-kspkg, Nenkai/ACEvo.Package, sa413x/kspkg-viewer) read the
  table as the last 32 MB, which lands mid table on these builds and finds nothing. Their entry
  layout, key and hash still match.
- This repository's `acevo-tools pkg` tries 64 MB first and falls back to 32 MB, as the old
  `kspkg.py` did. Its `info` command prints the slot count, the quick check after a game update, and
  `verify` recomputes every hash.
- Community tooling reports that with `content.kspkg` absent the game reads the same paths from a
  `content\` folder next to the exe. Never verified.
- Repacking works in principle by appending data before the table and writing the table again at the
  new `size - 64 MB` in hash order. Never used.

## Seen on 0.10.1

- The unchanged old `kspkg.py` listed the 0.10.1 package fine, and `acevo-tools pkg` reads the same
  151,838 entries with no hash mismatch, so the 64 MB table and the slot format hold.
- Free roam loads `content\tracks\eifel\eifel.scene`, a path the 0.9 packages did not have.

Sources are the C++ mod's brain, `docs/systems/content-package.md`,
`docs/systems/package-override-layer.md`, `memory/community-tools-assume-32mb-toc.md` and the
docstring of its old `tools/kspkg.py`.

