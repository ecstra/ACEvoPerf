<p align="center">
  <img
    width="760"
    alt="ACEvoPerf"
    src="assets/header.png" />
</p>

<h3 align="center">Higher FPS and less stutter in Assetto Corsa EVO</h3>

<p align="center">
  <br>
  <a href="https://github.com/ecstra/ACEvoPerf/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/ecstra/ACEvoPerf?label=release&color=brightgreen"></a>
  <a href="https://github.com/ecstra/ACEvoPerf/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/ecstra/ACEvoPerf/total?color=blue"></a>
  <a href="https://www.overtake.gg/downloads/acevoperf.86467/"><img alt="Mod page on Overtake" src="https://img.shields.io/badge/overtake.gg-mod_page-E10600.svg"></a>
  <a href="LICENSE"><img alt="GPLv3 licence" src="https://img.shields.io/badge/licence-GPLv3-yellow.svg"></a>
  <br><br>
</p>

> [!NOTE]
> This page describes version 0.5, which isn't out yet. The latest release, 0.4, is for the game's 0.9 update. Don't install it on 0.10.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/fps-dark.svg">
  <img width="100%" alt="FPS and 1% low without and with ACEvoPerf in free roam and in a race" src="assets/fps-light.svg">
</picture>

<sub>Measured on an RTX 3060 laptop with 6 GB of VRAM at 1080p, using DLSS Ultra Quality, or DLAA for the highest settings. A lap alone on a race track runs about the same as before.</sub>

## Missing buildings are back

<table>
  <tr>
    <th width="50%">Without</th>
    <th width="50%">With ACEvoPerf</th>
  </tr>
  <tr>
    <td><img alt="A street in Nürburg with empty fields beside the road" src="assets/street-without.jpg"></td>
    <td><img alt="The same street with its houses, church and fences" src="assets/street-with.jpg"></td>
  </tr>
  <tr>
    <td><img alt="A road under a bridge that has no walls" src="assets/bridge-without.jpg"></td>
    <td><img alt="The same bridge, complete" src="assets/bridge-with.jpg"></td>
  </tr>
</table>

<sub>The same moments of one replay, at the highest graphics settings.</sub>

## What else gets better

- Less stutter on busy servers
- Sharper roads, signs and textures
- Traffic no longer shakes or jumps
- Grass no longer throws your car into the air
- Faster map and menus
- No freeze when you leave free roam

## Install

1. Close the game and [download the zip](https://github.com/ecstra/ACEvoPerf/releases/latest).
2. In Steam, right-click the game and choose **Manage**, then **Browse local files**.
3. Drag both items from the zip into that folder and replace the old file.

<img width="100%" alt="Dragging dstorage.dll and the acevoperf folder from the zip into the game's folder" src="assets/install.svg">

ACEvoPerf 0.5 is made for Assetto Corsa EVO 0.10.2. It's tested on Windows 11 with an NVIDIA card. AMD and Intel cards, Windows 10 and Linux are untested so far.

<details>
<summary><b>Updating from version 0.4 or earlier</b></summary>
<br>

First delete every file in the game's folder whose name starts with `acevo_`.

</details>

<details>
<summary><b>The mod is off after a game update</b></summary>
<br>

The update probably restored the original `dstorage.dll`. Copy the one from the zip again.

If the mod doesn't support the new game version yet, it shows a message and stays off.

</details>

<details>
<summary><b>Turning off a single fix</b></summary>
<br>

Open `acevoperf.toml` in the `acevoperf` folder with a text editor. Change the fix from `true` to `false` and restart the game.

If you delete the file, the mod creates a new one with everything turned on.

</details>

<details>
<summary><b>Reporting a problem</b></summary>
<br>

Move the `acevoperf` folder out of the game's folder and try again. If the problem is still there, it's a bug in the game, so please report it to Kunos.

Otherwise [open an issue](https://github.com/ecstra/ACEvoPerf/issues) or post on [Overtake](https://www.overtake.gg/downloads/acevoperf.86467/). Tell me what happened and which graphics card you have, and attach `acevoperf.log` from the `acevoperf` folder. The mod removes your user name from the log.

</details>

## Uninstall

Delete the `acevoperf` folder.

<img width="100%" alt="Deleting the acevoperf folder from the game's folder" src="assets/uninstall.svg">

## Development

To build the mod or add a fix, start with the [developer documentation](docs/README.md) and [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

Copyright (C) 2026 Gautam S (ecstra). ACEvoPerf 0.5 and later is free software under the [GNU General Public License, version 3](LICENSE) only, and comes with no warranty.

<details>
<summary><b>Additional permission and older versions</b></summary>
<br>

**Additional permission under GNU GPL version 3 section 7.** If you modify this program, or any covered work, by linking or combining it with Assetto Corsa EVO, or with the Microsoft, NVIDIA, AMD or Intel runtime libraries that the game or this program uses (or modified versions of any of them), containing parts covered by the terms of their owners, the licensors of this program grant you additional permission to convey the resulting work.

Versions up to 0.4 stay under the MIT licence.

</details>
