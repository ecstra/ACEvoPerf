---
name: BUG-013-some-traffic-cars-slide-with-still-wheels-and-vanish-after-a-crash
kind: bug
description: in free roam some of the traffic slides along with wheels that do not turn, sunk into the ground to the rims, and a traffic car that crashed is gone after a while
updated: 2026-12-25
links: [bugs/BUG-004-the-terrain-shows-through-the-road-in-free-roam.md, bugs/BUG-012-the-world-map-and-the-small-map-stop-loading-in-free-roam.md]
author: ecstra
editor: ecstra
status: open
severity: nit
area: render
reported: 2026-12-22
---

## Problem

The owner's words on 2026-12-22, "the vehicles (npc) tires are not moving and are under the ground (it looks like some, only some, npc vehicles are just sliding on ice)" and "they just disappear in a while if they crash".

## Evidence

- 0.10.2 under PIX with the player build of 50def09, which has none of the four drawing and memory fixes, session `captures-2-20261222`. A screenshot in that folder shows a car with its rims cut off by the ground.
- Only some of the cars do it. Not yet seen is whether it follows the distance, how full the texture pool is, or PIX, and whether it happens in normal play.
- 2026-12-24, session `order-2-20261224`, picture `truck.webp`, a fire truck driving beside him. The owner says it "is wobbling up and down".
- 2026-12-24, 17:18, the owner in chat, "traffic jumping up and down randomly through the road and in the air".
- 2026-12-25, 11:33, the owner. "I touch a car in freeroam and it goes underground (not part of this fix, it happened before as well, just telling now). Perhaps thats a clue". One of his two pictures shows a white off road car he had hit, in session `steps-2-20261225` at 11:24:19. In the recording its middle drops by 0.25 m within a third of a second of the touch and stays there, `logs/tools/touch4.py`.
- 2026-12-25, 12:19, two more pictures of the owner's, a dark off road car and a camper he had touched, session `ground-snap-1-20261225`. The recording has five touched cars at 12:14:30, 12:14:59, 12:17:26, 12:19:01 and 12:19:35. Each is lifted by 0.10 m in the frame it is let go and falls from there. The camper came to lie 0.21 m lower than it had driven, `logs/tools/touch6.py`, and its shape ends at 0.27 m.
- 2026-12-25, 12:25, the owner, "it still sometimes "pops" up as if it was too low and it came up to the road". In the two drives before that, `steps-2-20261225` and `ground-snap-1-20261225`, the only cars within 15 m whose height made a step of over 7 cm were the ones he had just touched. The game throws such a car up by 0.10 to 0.22 m before it falls, `logs/tools/rise2.py`. **Three other reasons were looked at and are not it there.** The game's lift onto the ground from 50 to 40 m is 4 cm at most over 145 cars, `rise1.py`. Road pieces short of their detail came up in 71 of 237,802 readings of four drives, never for over a second, `roads1.py`. And a loaded road piece moves by 0.2 cm in the middle as it changes its detail at 182 m, and by more only at 909 m.
- 2026-12-25, 15:33, a clip of the owner's, `logs/cleaned-1-20261225/video/`, "a car coming up from ground". In its last 5 s he meets a black off road car head on at the roundabout by the Ringwerk, at some 40 km/h. From the touch on the car goes up at the front, turns over and lies on its roof. Before the touch it stands on the road as it should. So this too is a touched car, thrown much higher than the 0.10 to 0.22 m above. The rest of the clip was looked at once a second only, and only its last 14 s.

## Cause

- **A touched car drops onto its belly.** Until it is touched a traffic car is moved along its way and set on the ground. Then the physics lets it go, as a body with the car's solid shape, and that shape has no wheels. Of the 23 shapes of road cars, vans and trucks in the game's files, all but one end 12 to 29 cm above the foot of the wheels, `logs/tools/belly.py`. The white car's ends at 0.29 m and the fire truck's at 0.25. So the car falls by that much and its wheels go under the road. The game's list of its 24 traffic cars, `system/traffic_settings.trafficsettings`, names that shape as each one's `collider_path` and sets no more than 6 cm between it and the picture, `mesh_up_offset`, 0 for most. So nothing makes up for the missing wheels. `logs/tools/traffic1.py` reads the list.
- **A car that crashed is gone after a while** since the game clears it away. It has a reason of its own for it in the exe, "wreck settled".
- Open are the cars that drive sunk to the rims and with wheels that stand still, without having been touched. The road's surface that comes in late, BUG-004, and a coarse model that waits for the finer one are guesses.

## Fix

None yet for any of it. For the touched ones the solid shape could reach down to the wheels' foot, by stretching its lower part as the game loads it. Where the game takes the shape is not read yet, and what the player's car does against a deeper one has to be looked at. Lifting the picture instead, through `mesh_up_offset`, would leave the solid part of the car too low for whatever drives into it. The list itself lies in the package, and a changed file of that is met by the hash check online.

**Kept for later as QoL**, on the owner's word of 2026-12-25. At 12:24, "Or perhaps we skip it cuz it doesnt add any value and its just QoL and move on to World fix?" and a minute later "oh right, it still sometimes "pops" up as if it was too low and it came up to the road. Perhaps we can fix it after all? just marked as QoL?" It stands in TODO-025. To take it up again, the solid body of a traffic car is a `TrafficBodyHandle`, whose shared pointer has its table at `0x34C7BC8`, and the code that makes one names that table, at `0x91323A`, `0x95327F`, `0x96D743` or `0x9B7950`. None of the four is read.
