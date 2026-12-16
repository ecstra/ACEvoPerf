---
name: staying-working-across-game-updates
kind: doc
description: how long lived mods survive frequent game updates and tell players when they cannot, and the mechanism recommended for ACEvoPerf, from the 2026-12-16 research
updated: 2026-12-16
links: [docs/ops/reading-the-game-s-code-and-memory.md, docs/systems/engine-flags.md]
author: ecstra
editor: ecstra
---

# Staying working across game updates

From a research pass on 2026-12-16. The owner accepts that the mod may not work on a new game version until it is updated, as Sodium does on each Minecraft update, as long as players are told clearly that it is off and why.

## Recommended for ACEvoPerf

1. **Each feature gates itself.** The DirectStorage pass through always runs. On a build stamp the mod does not know, every patching feature stands down on its own, the game runs untouched, and the log gets one line.
2. **Porting offline with an `acevo-tools` command.** For each offset the tool keeps an anchor, a log string, an engine flag's name, an RTTI class or a caller chain, plus a short pattern with wildcards. It finds each offset again in the new exe, refuses anything that matches more than once, checks the bytes it will replace and prints the new table for the owner to review. Field offsets such as `0xD3C0` are read back out of the instruction that uses them. Where every anchor lands at the same address with the same bytes, the old table moves to the new stamp as it is. A hotfix then costs minutes plus the owner's launch, or hours where Kunos rewrote a patched function.
3. **One message per new build.** The log line always. The first time the mod meets an unknown stamp it also shows one message box from its own thread, never the game's, saying ACEvoPerf is off on this game version, the game runs normally, and where to update. It remembers the stamp so the box never repeats, and it makes no network call. Whether the box takes focus from the game in full screen, and whether the first DirectStorage call comes before the window opens, is for one owner launch to show.
4. **Releases** on GitHub, Overtake and Nexus, with the supported game version in each release title.

Content edits, as `docs/research/lighter-content-through-the-package.md` describes, never touch the exe and survive exe updates, keyed by the hash of each source entry.

## What the big ecosystems do

- **Exact version gates with pass through are standard.** Cyber Engine Tweaks keeps a list of vetted builds and logs `Unsupported game version!`. RED4ext logs an error and does not load when the game is too old. SKSE disables plugins one at a time as incompatible with the game's version, then shows a blocking box that suggests quitting, because gameplay plugins can damage saves. A performance mod risks no saves, so it does not block.
- **Address databases.** Skyrim's Address Library maps stable ids to offsets per version, kept by one author working in IDA, with no public account of how the ids are made. Turnaround was the same day for Skyrim 1.6.1130. Fallout 4's large next gen update took about 3 weeks, and players kept downgrader tools meanwhile.
- **Two traps SKSE names.** Plugins that rely on the layout of game structures break when a layout changes even with the addresses right, and mods that patch the middle of a function need a manual update every version. The tile wait patch is mid function, so its byte check stays.
- **Addresses from the developer.** Before game patch 2.12, RED4ext shipped a release per patch. Since 2.12 CD Projekt ships `cyberpunk2077_addresses.json` with the game, about a million entries from its linker map, which made RED4ext version agnostic. Game patch 2.51 still took RED4ext 6 days, and CD Projekt ran a rollback branch while modders caught up.
- **How long patterns survive.** Elden Ring's er-patcher needed new patterns only at game 1.05 and 1.12 across about two years of patches. Its 1.12 fix shows both ways a pattern fails, a field offset and a jump distance written in as fixed bytes where wildcards would have held, and a pattern that still matched while the byte to patch had moved within it, the silent wrong match that the byte check after a match exists for. The C++ mod's search for engine flags by name held from 0.9.0 to 0.9.1 and still found its flags on 0.10, as `docs/systems/engine-flags.md` says, so anchors on names last far longer than fixed addresses.
- **Minecraft.** Mixin injections that match nothing fail silently unless marked required. Fabric refuses to launch on a version mismatch and lets players override that in a file. Refusing to launch suits gameplay mods, not a performance mod.

## Telling the player

- A Windows toast fits poorly, since Windows turns on Do Not Disturb during games and full screen apps, and an unpackaged DLL needs a registered app id or must borrow PowerShell's.
- An in game overlay needs a Present hook and text drawing, a large new surface.
- No study of what players find least annoying turned up. The box once per build is an inference from SKSE's complaints and RED4ext's restraint.

## Angles the usual answers leave out

- Asking Kunos for a linker map or symbol hashes with each build, as CD Projekt does, would be the biggest single win.
- Writing engine flags by name through their registration rather than patching code, wherever a fix allows it, since names survive updates.
- Where anchors fail, Ghidra's Version Tracking matches functions between builds with no GUI through ghidriff.

## Alternatives, briefly

- **Scanning patterns at run time on unknown builds** works on day one for small hotfixes, but it breaks the rule that every patch names its build, risks the silent wrong match and costs startup time. It needs the owner to change that rule.
- **A full address id database like Skyrim's** is too much for about 6 offsets.
- **An update check from inside the DLL** adds network code, antivirus suspicion and a crate for little gain, since the box already gives the link. GitHub allows 60 anonymous requests an hour.
- **Tagging the game's window title** is cheap and quiet but invisible in full screen, and untested.

## Where evidence is thin

How Overtake handles update alerts is unconfirmed, probably XenForo resource watching. No 0.10.2 notes were out on 2026-12-16, and past ACE hotfixes came every 2 to 6 weeks.

## Sources

- Cyber Engine Tweaks, github.com/maximegmd/CyberEngineTweaks/blob/master/src/Options.cpp
- RED4ext, github.com/WopsS/RED4ext/blob/master/src/dll/App.cpp, its v1.23.0 notes, github.com/WopsS/RED4ext/releases/tag/v1.23.0, Addresses.cpp and issue 169
- The Cyberpunk rollback branch, pcgamer.com/games/rpg/cd-projekt-rolls-out-a-new-cyberpunk-2077-beta-branch-so-people-can-keep-playing-while-modders-catch-up-to-the-2-2-update
- SKSE's plugin manager, github.com/ianpatt/skse64/blob/master/skse64/PluginManager.cpp
- The Address Library, github.com/meh321/AddressLibraryDatabase, and the 1.6.1130 turnaround, steamcommunity.com/app/489830/discussions/0/4039229127173282273
- F4SE and the next gen update, forums.nexusmods.com/topic/13482003-fallout-4-script-extender-and-the-next-gen-update, and the downgrader, nexusmods.com/fallout4/mods/81630
- er-patcher's history, github.com/gurrgur/er-patcher/commits
- Mixin callback injectors, github.com/SpongePowered/Mixin/wiki/Advanced-Mixin-Usage---Callback-Injectors, and Fabric overrides, docs.fabricmc.net/players/troubleshooting/dependency-overrides
- Do Not Disturb in games, pureinfotech.com/enable-do-not-disturb-mode-stop-notifications-windows-11/, and toasts from other apps, learn.microsoft.com/en-us/windows/apps/design/shell/tiles-and-notifications/send-local-toast-other-apps
- ghidriff, pypi.org/project/ghidriff/
- GitHub's rate limits, docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api
- An ACE 0.9.1 hotfix, support.505games.com/support/solutions/articles/150000233185-assetto-corsa-evo-0-9-1-hotfix-1st-sept-2026-
