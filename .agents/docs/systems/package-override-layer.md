---
name: package-override-layer
kind: doc
description: how the C++ mod served loose files in place of package entries through file hooks and virtual offsets in the table
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
---

# Package override layer

Everything here was learned on 0.9.1, so each fact needs rechecking on 0.10.

The old mod served loose files from `<game>\acevo_mods\<package path>` in place of entries of
`content.kspkg`, or as new entries, and never wrote the package on disk.

## How it worked

1. At attach it collected the loose files (paths lower cased, with backslashes) and hooked
   `CreateFileW`, `CreateFileA`, `CreateFile2`, `ReadFile` and `CloseHandle` in the import tables of
   every loaded module except kernel32, kernelbase and ntdll. It remembered every handle opened on
   the package.
2. At the first read of the table it read and decoded the real table through the original functions
   and found each loose file's slot by its FNV-1a hash with a binary search. A replaced entry got the
   loose file's size, a virtual offset and bit 8 cleared. A new path got a slot inserted in hash
   order. Virtual offsets started past the end of the package, aligned to 64 KB. It encoded the table
   again and answered every later read of the table range from that copy.
3. A plain file read at a virtual offset was served from the loose file, with the file position moved
   on as if the package held the data.
4. A DirectStorage request at a virtual offset had its source swapped, inside the queue wrapper, for
   an `IDStorageFile` opened on the loose file, with the offset rebased.

## What it served

- Player files from the mods folder.
- Two fixes generated from the player's own package at startup, the trackside big screen flipbook
  header with one mip level and the UI stylesheet with seven hover and focus selector parts
  narrowed. A player's own file for either entry won over the generated one.
- 0.10.1 fixes the billboards natively, and its patch notes claim UI fixes of its own.

## Limits worth keeping

- Only the 64 MB table was recognised, by its first slot hashing to its stored hash.
- Paths over 223 bytes were skipped. `.texturemips` files stream by 64 KB tile, so a replacement has
  to keep the cooked layout.
- Table reads it could not see reached the game unedited, among them overlapped handles,
  DirectStorage, mapped views, `ReadFileEx` and modules loaded after the hooks went in. 0.9.1 read the
  table through the C runtime, which uses none of those.
- A loose file stayed open for the life of the process once requested, so it could not be edited
  while the game ran. Files were collected once, so adding one needed a restart.
- Building the table copy cost 80 ms at startup. Keeping only the replaced slots instead of the whole
  64 MB copy saved about 60 MB of commit.
- One public multiplayer server accepted a join with served files and the game logged no integrity
  complaint.

Sources are the C++ mod's brain, `docs/systems/package-override-layer.md` and
`docs/research/optimisation-deepdive-2026-09-12.md`.

