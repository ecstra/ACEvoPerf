---
title: Irregular traffic movement on servers
summary: The game interpolates traffic cars over a fixed time after each packet, but the positions can be unevenly spaced in time, or the packets can arrive too far apart.
found: '2026-12-30'
version: 0.10.2
fixes: [traffic-smoothing]
code:
  - ['0x2678580', 'Traffic packet processing']
  - ['0x26791B1', 'Position interpolation over 90 ms, limited to 1.5 times the distance']
references:
  - ['Mirror Networking, SnapshotInterpolation.cs, line 267', 'https://github.com/MirrorNetworking/Mirror/blob/ff17fbdad17dd9229a9fb1e1ffd7ee58ce33e1f8/Assets/Mirror/Core/SnapshotInterpolation/SnapshotInterpolation.cs#L267', 'Interpolates between two snapshots by the timestamps of the server, on a timeline that runs behind the server by a buffer time.']
  - ['Snapshot Interpolation, Gaffer On Games', 'https://www.gafferongames.com/post/snapshot_interpolation/', 'Delays the display by several packet intervals, so that the next position is very likely to be available even after packet loss.']
---

## Symptoms

On servers, traffic cars repeatedly slow down and then accelerate abruptly, or stop between two updates. Traffic in single player is not affected.

## Root cause

When a packet arrives, the game moves the car from its displayed position to the received one over 90 ms. The car then continues at the same speed for up to 45 ms and stops until the next packet arrives. This works only if packets arrive at least every 135 ms and each one covers the same driving time. Neither of the two recorded servers met both conditions.

On the first server, a packet for each car arrived about every 96 ms, but the distance between two positions corresponded to either 80 or 120 ms of driving. This suggests that the server updates its traffic every 40 ms and sends the positions at a different rate. The displayed speed is therefore too low after one packet and too high after another. The packets contain a timestamp from the server, which the game does not use. On this server it increased by about 95 ms per packet, so it appears to be the send time rather than the time of the simulated position.

On the second server, the distances matched the intervals, but the packets for a car arrived about 95, 190 or 380 ms apart. A calculation from these packets shows the cars standing still for 44% of the time.

## Fix in ACEvoPerf

ACEvoPerf calculates the driving time between two packets from the distance and the speed of the car, and interpolates over that time. The result is limited to a deviation of 60 ms from the time of arrival. The table shows the share of time for which traffic was displayed within 10% of its actual speed. The values for the game were calculated from the recorded packets, and those for ACEvoPerf were counted while driving. Both include only cars faster than 5 m/s.

| | Game | ACEvoPerf |
|---|---|---|
| First server | 18% | 99% |
| Second server | 13% | 47% |

The result on the second server is not sufficient, probably because ACEvoPerf 0.5.0 displays traffic with a fixed delay of only 100 ms.

## Suggested fix

Include the simulation time of each position in the packet and use it for the interpolation [\[1\]](#reference-1). Choose a delay of several packet intervals, so that the next position is usually available [\[2\]](#reference-2).
