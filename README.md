<p align="center">
  <br>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
    <img width="560" alt="ACEvoPerf" src="assets/logo-light.svg">
  </picture>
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

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/fps-dark.svg">
  <img width="100%" alt="FPS and 1% low, normal and with ACEvoPerf, in free roam and in a race" src="assets/fps-light.svg">
</picture>

<br>

<sub>RTX 3060 laptop with 6 GB of VRAM, at 1080p with DLSS</sub>

## Missing roads and buildings are back

<img width="100%" alt="A bridge in Nürburg, without its walls in the normal game and complete with ACEvoPerf" src="assets/bridge.webp">

<img width="100%" alt="A street in Nürburg, buried under gravel with tyres in the air in the normal game, and with its road and houses with ACEvoPerf" src="assets/road.webp">

## Also fixed

- Stutter on busy servers
- Blurry roads, signs and textures
- Traffic that shakes or jumps
- Grass that throws your car into the air
- Slow map and menus
- The freeze when you leave free roam

## Install

1. Close the game and [download the zip](https://github.com/ecstra/ACEvoPerf/releases/latest).
2. In Steam, right-click the game and choose **Manage**, then **Browse local files**.
3. Drag both items from the zip into that folder and replace the old file.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/install-dark.svg">
  <img width="100%" alt="Dragging the acevoperf folder and dstorage.dll from the zip into the game's folder" src="assets/install-light.svg">
</picture>

For version 0.10.2 of the game. Tested on Windows 11 with an NVIDIA card. If you play on AMD, Intel or Linux, please [tell me how it runs](https://github.com/ecstra/ACEvoPerf/discussions/new?category=how-it-runs).

## Uninstall

Delete the `acevoperf` folder.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/uninstall-dark.svg">
  <img width="100%" alt="Dragging the acevoperf folder from the game's folder into the recycle bin" src="assets/uninstall-light.svg">
</picture>

## Help

<table>
  <tr>
    <td><b>Updating from 0.4 or older</b></td>
    <td>First delete every file in the game's folder that starts with <code>acevo_</code>.</td>
  </tr>
  <tr>
    <td><b>Mod is off after a game update</b></td>
    <td>Copy <code>dstorage.dll</code> from the zip again.</td>
  </tr>
  <tr>
    <td><b>Turning off a single fix</b></td>
    <td>Set it to <code>false</code> in <code>acevoperf/acevoperf.toml</code> and restart the game.</td>
  </tr>
  <tr>
    <td><b>Something is wrong</b></td>
    <td><a href="https://github.com/ecstra/ACEvoPerf/issues">Open an issue</a> and attach <code>acevoperf/acevoperf.log</code>.</td>
  </tr>
  <tr>
    <td><b>Question or idea</b></td>
    <td>Post it in <a href="https://github.com/ecstra/ACEvoPerf/discussions">Discussions</a>.</td>
  </tr>
</table>

## Development

See the [developer documentation](docs/README.md) and [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[GPL version 3](LICENSE) with an [additional permission](docs/licence.md). Versions up to 0.4 are under the MIT licence.

The mod includes [mimalloc](https://github.com/microsoft/mimalloc) by Microsoft. Its licence and those of the Rust libraries are in `acevoperf/licences.txt`.
