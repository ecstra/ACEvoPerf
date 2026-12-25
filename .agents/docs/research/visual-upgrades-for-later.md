---
name: visual-upgrades-for-later
kind: doc
description: which upgrades to the game's look a mod could add from outside, what they cost and what Custom Shaders Patch and others teach, kept for after 80 fps
updated: 2026-12-25
links: [docs/research/ranked-methods-for-free-roam.md, decisions/DEC-008-speed-comes-first-and-better-looks-come-later-as-an-option.md]
author: ecstra
editor: ecstra
---

# Visual upgrades for later

From one web search and a read of the game's files on 2026-12-22, kept for after 80 fps. Nothing here has been tried. The costs for our machine are estimates at 1440x810 on the RTX 3060 Laptop, and the measured ones name their card.

0.10 already has much of what Custom Shaders Patch added to the first game, among it screen reflections, wetness, puddles, cloud shadows, light through leaves and a set of photo looks. The gaps are far trees, the steadiness of shadows and ambient light.

## The best picture for the cost

| Upgrade | Cost here | Main risk | Where it comes from |
|---|---|---|---|
| Far trees lit like near ones | About nothing | Needs our own shader for the tree cards | 28 of 51 near tree materials carry fields for the crown shadowing itself, and none of the 57 far cards do. No launch has shown that this is why far forest looks flat |
| Sun shadows that hold still and are reused | Saves up to 0.7 ms | Frozen sway, car shadows that lag | Skyrim Community Shaders measured 10.03 to 9.60 and 13.89 to 12.60 ms, with the crawling gone |
| Finer contact shadows on grass and leaves | 0.1 to 0.2 ms | Noise on thin leaves | 0.13 ms at 1080p on an RTX 4070 Laptop. The game has such a pass, at half resolution in the owner's settings |
| Bounce light in place of today's ambient occlusion | About 0.6 ms more | Ghosting, light lost at the screen's edges | 1.07 ms at 1080p in half resolution on an RTX 2080, in the paper |

- The steady shadows are the one that is prettier and faster at once.
- The owner on 2026-12-25 at 10:24. "Perhaps we can make the game look better using some shaders that are more advanced while getting more performance at the end then who knows." So each shader of ours is weighed for both, a better look and less work for the card. The first to look at are far trees lit like near ones, which would also hide the moment a flat tree turns into a real one, BUG-032, and houses that blend from one detail step to the next, BUG-031.
- Changing materials or models meets the hash check online, so a shader is the safer way in.

## Left alone

- Tone mapping, since the game ships its own looks and an HDR mod exists.
- Reflections and wet roads, since the engine names both. Whether they run in free roam is not checked.
- ReShade style filters, and RTX Remix, which needs old games.

## What Custom Shaders Patch teaches

- It loads as a DLL beside the game, as ours does, and it supports two fixed game versions, which EVO does not give us.
- Servers can ask for a version of it and check files, which is how online play stays fair.
- Its releases broke things often enough that its own page marks four as buggy.
- No measured cost per effect was found.

## Another project

Prism, by Real Sim Roads, sells itself as a custom shaders patch for EVO for 4 dollars a month. It loads as `dinput8.dll` and replaces 71 of the game's shaders with ones that compute light by wavelength. Two mods that both swap shaders in one game can clash, so ours has to notice another one and step aside where they meet.

It does not aim at speed. Nothing found claims it raises the frame rate, and it has no feature for culling, detail levels, shadows or memory. Its release notes say the new shading adds maths and that speed and video memory vary by card, and its author saw no noticeable drop at 3440x1440 and 100 fps. No independent test was found, and its own pages could not be read, so this comes from search excerpts and one article.

## What players complain about

A word match over 347 English Steam reviews since 2026-12-09 found performance or crashes in 73, foliage in 6 and flicker in 3. So speed matters more to players than looks today.

## Fair play

An upgrade never thins fog, leaves, rain or darkness, since that would show a player more than others see.

## Sources

- Steady shadows: https://github.com/community-shaders/skyrim-community-shaders/pull/3543
- Contact shadows: https://github.com/community-shaders/skyrim-community-shaders/pull/2890
- Bounce light: https://arxiv.org/abs/2301.11376
- Custom Shaders Patch's server options: https://github.com/ac-custom-shaders-patch/acc-extension-config/wiki/Misc-%E2%80%93-Server-extra-options
- Prism: https://simracingcockpit.gg/assetto-corsa-evo-mods/
