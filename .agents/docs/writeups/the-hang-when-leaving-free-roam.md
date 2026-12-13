---
name: the-hang-when-leaving-free-roam
kind: doc
description: a dated write-up for players and Kunos of why 0.10.1 could hang leaving free roam, how it was found and how ACEvoPerf deals with it
updated: 2026-12-13
links: [bugs/BUG-001-the-game-hangs-after-free-roam-with-its-resource-manager-spinning.md, build-specs/BUILD-005-cancel-a-tile-wait-once-the-game-has-stopped.md]
author: ecstra
editor: ecstra
---

# The hang when leaving free roam

Found and fixed by ACEvoPerf on 2026-12-13, on Assetto Corsa EVO 0.10.1+release.112 (exe stamp `0x6B1BDFE2`). This is our own reading of the game, written for players and for Kunos.

## What players saw

Leaving free roam, to the menu or to the desktop, the game could stop responding for good, with the window frozen and only ending the process getting out. It happened with no mods installed, in about half the sessions on a 6 GB RTX 3060 at Ultra view distances.

## What was wrong

Two parts of the game end up waiting on each other.

- Textures in 0.10 keep their sharper detail in a fixed 1 GB block of video memory, cut into 16,384 tiles of 64 KB. A tile that is let go only becomes free again a few frames later, once the graphics card is surely done with it.
- Leaving free roam, the game's main thread tears the world down. Part of that waits for a terrain job to finish.
- That terrain job is creating a texture and needs tiles. When the block is full, it waits for tiles to come free.
- Tiles only come free as frames are drawn, and frames are drawn by the main thread, which is waiting for the terrain job.

So neither side can move. The loading threads keep retrying many thousands of times a second, which is why the game looks busy while it is stuck.

## How it was found

- Memory dumps of the hung game, read with Microsoft's debugger, showed the main thread inside the free roam teardown, waiting on the terrain job, and the loading threads in the loop that takes tiles from the block.
- Reading the frozen game while it hung showed the block at 16,384 of 16,384 tiles in use.
- A development build that logs every error the game raises showed none before the hang, which ruled out a crash being swallowed.

## How ACEvoPerf deals with it

- The tile loop already has a cancel switch, and the code behind it already knows how to give tiles back and leave the texture as it was. Nothing on that path ever set it.
- The mod watches the loop's wait. Once no frame has been drawn for 10 seconds and Windows reports the game's window as not responding, it sets that switch for the stuck load. The game's own code then cancels the load cleanly, the terrain job finishes and leaving free roam carries on.
- Normal loads pause frames for up to about 7 seconds, and switching to another window keeps the game responding, so neither ever counts. Nothing else in the game changes.
- The mod checks the game's build and the exact bytes it changes before it changes anything, and steps aside on any other version.

## What would fix it in the game

Making tiles free again by the graphics card's own progress rather than the main thread's frame count, or letting a load that finds the block full give up and try later instead of waiting, would remove the cycle at its root. Sizing the block from the card's free memory would also make it fill far less often.
