---
name: where-every-fix-works
kind: rule
description: the settings, hardware, systems, displays, modes and conditions every fix has to work under before it counts as done
updated: 2026-12-26
links: []
author: ecstra
editor: ecstra
---

Every fix does its work under every condition below. The reference laptop is one of them and never the measure.

## The conditions

- **Settings:** every graphics setting of the game from the lowest to the highest, MSAA among them, in any combination a player can choose.
- **Upscaling:** DLSS, DLAA, any other upscaler the game offers, and none. Frame generation on and off.
- **Processor:** AMD and Intel, from the game's minimum to the newest, with any number of cores.
- **Graphics card:** NVIDIA, AMD and Intel, in desktops and laptops.
- **Memory:** any amount of video memory and of RAM, down to the game's minimum.
- **System:** Windows, and Linux through Proton.
- **Display:** every resolution, ultrawide and triple screens, HDR, a frame cap and any refresh rate.
- **VR:** any headset the game supports, and every way the game draws for one, both eyes in one pass, one after the other and four views.
- **Mode:** free roam, multiplayer, races, replays and the garage.
- **World:** every track, every car, day and night, rain and dry.
- **Surroundings:** overlays and recorders, other mods, and a slow disk.
- **Time:** a session of several hours, with graphics changes, pauses and changes of track in it.

## What that asks of a fix

- **Before it is built**, its build spec goes through the conditions one by one under Edge cases and says how the fix does its work under each. A condition that changes nothing is said to change nothing, with the reason.
- **A fix that would only ever help under some of them is not built.** The gain has to reach every player.
- **A fix is done** once it works under all of them. One that rests under a condition is unfinished, and a todo names the condition until it is closed.
- **Standing down is the safety net and never the plan.** Where a fix meets something it does not know, it gives way to the game by itself, with one log line that says why. After an update of the game the mod switches itself off cleanly and never crashes it.
- **Proof** says for each condition whether it was tried and how, by a launch, by a test or in the lab, and which ones only a player's machine can show. What was not tried is never called working.
