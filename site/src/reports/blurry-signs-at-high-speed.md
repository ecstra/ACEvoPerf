---
title: Blurry signs at high speed
summary: The texture streamer runs once per second and does not request any textures if a load is pending, so signs can still be blurry when the car passes them.
found: '2026-12-25'
version: 0.10.2
fixes: [faster-streaming]
code:
  - ['0x2181120', 'Update of the texture streamer, reads the interval of 1,000 ms at offset 0xE0']
  - ['0x2184818', 'Pending load check']
references:
  - ['Texture Streaming Configuration, Unreal Engine', 'https://dev.epicgames.com/documentation/en-us/unreal-engine/texture-streaming-configuration-in-unreal-engine', 'The interval between two full updates is given in frames. Lower values make the streamer react faster and increase CPU usage.']
---

## Symptoms

At high speed, road signs become sharp only shortly before the car passes them, or not at all. In one recording, a motorway sign became sharp one to two seconds after it came into view, which corresponds to 45 to 90 m at 160 km/h.

## Root cause

About once per second, the texture streamer runs a pass to find textures that need a higher resolution. If any load is pending at that moment, including mesh loads, the pass only discards textures and does not request new ones. The next pass follows a second later. In two recordings with other ACEvoPerf fixes enabled, this affected 34 to 41% of all passes, usually with two or three loads pending.

## Fix in ACEvoPerf

ACEvoPerf reduces the interval to 250 ms and allows texture requests while up to 64 loads are pending. With the second change alone, eight signs per minute on a motorway left the view before they were sharp. In two later drives with both changes and further fixes, the figure was zero to two signs per minute, and signs became sharp within one second. It was not recorded for the unmodified game.

A pass takes about 0.1 ms on the main thread and an estimated 15 ms on a loading thread.

## Suggested fix

Shorten the interval, and suspend texture requests only when many loads are pending. In Unreal Engine, the interval is configurable and counted in frames [\[1\]](#reference-1).
