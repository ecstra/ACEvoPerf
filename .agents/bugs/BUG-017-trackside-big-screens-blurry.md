---
name: BUG-017-trackside-big-screens-blurry
kind: bug
description: the trackside big screens are visibly blurry because their flipbook ships cooked at half size with only three of twelve mip levels, and the engine picks its mip from the whole 8 by 8 sheet rather than the frame on show, so a coarse mip costs eight times the detail
updated: 2026-12-04
links: [docs/systems/content-package.md, docs/systems/package-override-layer.md, bugs/BUG-001-texture-low-mip-shown-before-streaming.md]
area: streaming
status: fixed
severity: bug
reported: 2026-09-12
parent:
author: ecstra
editor: ecstra
---

## Problem

Owner, 2026-09-12, with a screenshot of the Nürburgring GP start line, said "the displays within the
map is blurry, never noticed it till now (its a moving display)". Then, importantly, "there is a
display in main menu as well. and thats not blurry. The displays on track are blurry and looks
more like 32x32 not 256x256 or 512x512."

### What it is

The screens are `big_screen.mesh` placed six times by
`content\tracks\nurburgring\containers\big_screens.scene`. Their picture surface is
`big_screen_picture.material`, which binds one flipbook texture,
`content\tracks\common_assets\textures\flipbooks\led_evo_4096_64f.texture`, and animates it.

| material parameter | value |
|---|---|
| `Flipbook_Enable` | 1.0 |
| `Flipbook_Columns` | 8.0 |
| `Flipbook_Rows` | 8.0 |
| `Flipbook_Duration` | 8.0 s |
| `Flipbook_FrameBlending` | 1.0 |
| `ksMipScaler` | not set |

So one texture holds 64 frames in an 8 by 8 grid and the shader shows one at a time. No mip bias
comes from the material.

The menu display is a different thing and explains why it looks fine.
`interns\garage_ac_evo\materials\garage_display.material` has no flipbook at all, it is plain
static textures.

## Evidence

Headers decoded against `TextureMetadata` in `tools/data/proto_schema.txt`.

| flipbook | shipped | mipLevels | cook shrink | source PNG |
|---|---|---|---|---|
| **led_evo_4096_64f**, the track screens | 2048x2048 | **3** | **2x** | 4096x4096 |
| led_siati_4096_64f, same folder | 2048x2048 | 12 | 2x | 4096x4096 |
| logo_16-9_8x8, same folder | 4096x4096 | 13 | 1x | 4096x4096 |

The mip count is confirmed by arithmetic rather than inferred. Mips 0, 1 and 2 of a 2048 square
BC1 texture are 2097152 plus 524288 plus 131072 bytes, which is 2752512, exactly the size of the
shipped `.texturemips`. The tiling agrees, with 512 by 256 texel tiles of 64 KB,
`tileCountForSubresource` 32, 8 and 2, which is 42 tiles and the same 2752512 bytes.

So the asset loses detail twice before the engine even chooses a mip. It was cooked at a 2x shrink
from a 4096 source, unlike its sibling `logo_16-9_8x8` in the same folder, and it ships three mip
levels where its other sibling `led_siati_4096_64f`, identical in size and shrink, ships twelve.

Then the flipbook multiplies the cost of any coarse mip. Mip 0 gives 2048 divided by 8, so 256 by
256 per frame. Mip 2, the coarsest that ships, gives 512 divided by 8, so **64 by 64 per frame**
on a full size trackside screen, which is what the owner is seeing.

## Fix

Serve a replacement through the mod's own package override layer with the mip chain cut to one
level, so the engine has nothing coarse to fall back to and must sample the 2048 sheet. That is a
4x sharpening against the current worst case and it invents nothing. `tools/texture_mips.py`
writes a payload that is a byte for byte prefix of the shipped one, verified by hash. The cost is
that the texture stays fully resident, 2 MB. Committed as `9ffe4a3` on 2026-09-12.

The tool is committed, the asset is not. It is the game's own content, so each machine generates
it from its own `content.kspkg`.

What this does not recover is the 2x cook shrink. Getting 512 by 512 per frame needs the 4096
source art, which is not in the package. That half is Kunos's to fix and is worth reporting.

## Verification

Verified on the owner's machine on 2026-09-12, in four steps that each cut the fix down.

1. A fully rewritten header, mipLevels 1 with the tiling arrays trimmed, plus a 2 MB truncated
   `.texturemips`, served from `acevo_mods`. Sharp.
2. The same header alone, 219 bytes, no payload copy. Sharp. So the engine never reads past the
   tiles `tileCountForSubresource` claims, and the payload copy was never needed.
3. The original 243 byte header with a single byte changed, mipLevels 3 to 1, tiling arrays left
   exactly as they were. Sharp. So the engine reads only as many tiling entries as mipLevels says.
4. Built into the mod with no `acevo_mods` folder at all. The log reads
   `overlay: big screens, the flipbook ships 3 mip levels and is served as 1`, the generated
   `acevo_bigscreen.texture` is the original 243 bytes with byte 7 changed from 0x03 to 0x01, and
   the table rebuild reports `1 replaced`. Sharp.

Each step was worth taking, since it ended with one byte rather than a header rewrite and a 2 MB copy,
which is a lot less code running inside the game.

What is still not recovered is the 2x cook shrink, so the screens land at 256 by 256 per frame
rather than the 512 the source art would give. That half needs Kunos.
