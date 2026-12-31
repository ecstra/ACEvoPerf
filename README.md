<p align="center">
  <img
    width="760"
    alt="ACEvoPerf"
    src="assets/header.png" />
</p>

<h3 align="center">A performance mod for Assetto Corsa EVO</h3>

<p align="center">
  <br>
  <a href="https://github.com/ecstra/ACEvoPerf/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/ecstra/ACEvoPerf?label=release&color=brightgreen"></a>
  <a href="https://github.com/ecstra/ACEvoPerf/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/ecstra/ACEvoPerf/total?color=blue"></a>
  <a href="https://www.overtake.gg/downloads/acevoperf.86467/"><img alt="Mod page on Overtake" src="https://img.shields.io/badge/overtake.gg-mod_page-E10600.svg"></a>
  <a href="LICENSE"><img alt="GPLv3 licence" src="https://img.shields.io/badge/licence-GPLv3-yellow.svg"></a>
  <br><br>
</p>

> [!NOTE]
> Version 0.5 for the game's 0.10 update isn't out yet. This page already describes 0.5. The [latest release](https://github.com/ecstra/ACEvoPerf/releases/latest) is 0.4, which was made for 0.9. Don't install it on 0.10.

## Overview

ACEvoPerf makes Assetto Corsa EVO run faster and more smoothly. The gain is biggest in free roam, especially in towns and forests, and smaller on race tracks. It works in single player and online.

There is no installer. You copy one file and one folder into the game's folder.

## What it does

- Raises FPS in free roam
- Reduces stutter, including on busy servers
- Uses less VRAM
- Sharpens roads and signs sooner, and keeps textures sharp after you change the graphics settings
- Fixes houses, bridges and roads that go missing in free roam
- Fixes traffic that shakes or jumps when you get close
- Fixes cars being thrown into the air on grass
- Speeds up the map and the menus
- Fixes the freeze when you leave free roam

## Compatibility

ACEvoPerf 0.5 is made for Assetto Corsa EVO 0.10.2.

I test it on a Windows 11 laptop with an RTX 3060 and 6 GB of VRAM. I haven't been able to try it on an AMD or Intel card, on Windows 10 or on Linux yet. If you do, please [tell me how it runs](https://github.com/ecstra/ACEvoPerf/issues).

## Install

If you're updating from version 0.4 or earlier, first delete every file in the game's folder whose name starts with `acevo_`.

1. Close the game.
2. Download the zip from [Overtake](https://www.overtake.gg/downloads/acevoperf.86467/) or from the [latest release](https://github.com/ecstra/ACEvoPerf/releases/latest).
3. In Steam, right-click the game and choose **Manage**, then **Browse local files**.
4. Copy `dstorage.dll` and the `acevoperf` folder into the folder that opens. Replace the existing file when Windows asks.

A game update can restore the original `dstorage.dll`, which turns the mod off. Copy `dstorage.dll` from the zip again to turn it back on. If the mod doesn't support the new game version yet, it shows a message and stays off.

## Uninstall

Delete the `acevoperf` folder. You can leave `dstorage.dll` where it is. Without the folder it works like the original.

## Settings

Open `acevoperf.toml` in the `acevoperf` folder with a text editor. Each fix has its own line with a short description. To turn one off, change `true` to `false` and restart the game. If you delete the file, the mod creates a new one with everything turned on.

## Problems

First check whether it also happens without the mod. To do that, move the `acevoperf` folder out of the game's folder. If the problem is still there, it's a bug in the game, so please report it to Kunos.

Otherwise [open an issue](https://github.com/ecstra/ACEvoPerf/issues) or post on [Overtake](https://www.overtake.gg/downloads/acevoperf.86467/). Tell me what happened and which graphics card you have, and attach `acevoperf.log` from the `acevoperf` folder. The mod removes your user name from the log.

## Development

The mod is written in Rust. See the [developer documentation](docs/README.md) to build it or add a fix, and [CONTRIBUTING.md](CONTRIBUTING.md) before you open a pull request.

## Licence

Copyright (C) 2026 Gautam S (ecstra)

ACEvoPerf 0.5 and later is free software under the [GNU General Public License, version 3](LICENSE) only. You may use, change and share it. If you share a changed version, you share its code under the same licence. It comes with no warranty. Versions up to 0.4 stay under the MIT licence.

**Additional permission under GNU GPL version 3 section 7.** If you modify this program, or any covered work, by linking or combining it with Assetto Corsa EVO, or with the Microsoft, NVIDIA, AMD or Intel runtime libraries that the game or this program uses (or modified versions of any of them), containing parts covered by the terms of their owners, the licensors of this program grant you additional permission to convey the resulting work.
