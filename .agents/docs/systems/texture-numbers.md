---
name: texture-numbers
kind: doc
description: how shaders find textures by number on 0.10.2, how the game gives a deleted one's number back, and how the ground's materials name theirs
updated: 2026-12-23
links: [docs/systems/texture-streamer.md, docs/systems/the-free-roam-ground.md]
author: ecstra
editor: ecstra
---

# Texture numbers

Read on 2026-12-23 from the 0.10.2 exe, stamp `0x6B22C5E3`, from the shaders in it and from the frame captured on 2026-12-22. RVAs from the exe's base. S is the streaming object, the one `RENDERER_STREAMING` in `crates/acevo-sys/src/game.rs` leads to.

## The list

- One list of 999,424 entries holds all that shaders can reach. The game keeps a copy of it at S+0x300 that the card never reads, and the list the card reads at S+0x2D8. It writes an entry into the copy first and hands it on with `0x1EA1AF0`, which takes S, the first place and how many.
- Three stretches of it are handed out by the game. From place 0 come the values of materials, S+0x5678. From 0x74000 come what shaders write to, S+0x8020. From 0x94000 come textures and the buffers shaders read, S+0xA9C8, 393,216 places.
- A shader counts from the start of its stretch, so texture number 0 lies at place 0x94000. In place of a number of 131,072 or more it takes one of the first four, which stand for no texture, and it checks nothing else.
- A texture keeps one number that shows the detail loaded so far, and the game rewrites that entry in place as the detail changes. Beside it the texture has a number for each detail it could start at.

## A number's life

- As the renderer starts, `0x1E8F780` writes an empty entry in every place of the textures' stretch, through `0x207A430`, which takes the copy, the card, the place and 4 for a flat texture. An empty entry reads as zeros and touches no memory.
- A texture that is deleted puts its numbers and its memory on a list, `0x1EAF370` and `0x1EAF5B0`. Two frames later `0x1EA3B90` gives the numbers back at `0x1EA3C9A` and frees the memory after that.
- **The game leaves the entry standing**, so it leads to memory that is gone until the number is handed out again. That is what BUG-015 fell over.
- The mod's `acevo-texture-entries` stands at that call through `texture_entries` in `acevo-hook`. It writes the empty entry with the game's own two functions, and only then lets the number go back.

## A material's values

- A material holds one object for each place in the shader it fills, listed at +0x60. In such an object lie the length at +0x08, the place at +0x0C, a pointer to the game's own copy of the values at +0x10 and one to what they are on the card at +0x18, whose place in the shared memory is at +0x10.
- Setting a value, `0x213CBC0`, changes the game's copy alone. `0x2099310` hands all of a changed material's values on to the card, each through `0x213C860`, which queues a copy into the memory all materials share.

## The ground's materials

- The ground has a list of its materials at +0x540, 35 on the Eifel map, read once as the world loads. Each frame `0xC9E900` writes the number of each one's values into a table of 64 in the ground's own values, at +0xF8. A place with no material gets 0, whose entry is empty, so it is safe.
- A texel of the ground's heights holds a material's number in bits 16 to 21. No file on the Eifel map holds one above 34.
- The ground's pixel shader takes the values from place 4. The numbers of the textures start 168 bytes in, colour, normal, roughness, metalness, reflectance, occlusion, detail mask and satellite view, 4 bytes each and -1 for none.
- In the captured frame every ground material's colour and roughness texture is 512 texels wide or wider.
- A development build holds these numbers against the ones the game gives back, `ground_watch` in `acevo-diag`.
