---
name: BUG-028-cars-and-houses-flash-in-other-places-more-often-after-a-graphics-change-and-at-low-frame-rates
kind: bug
description: things in free roam jump to another place for a moment and back, far more often after any graphics change until the game is quit, and more the lower the frame rate
updated: 2026-12-25
links: [bugs/BUG-008-textures-sharpen-late-and-shift-sideways-in-free-roam.md, bugs/BUG-013-some-traffic-cars-slide-with-still-wheels-and-vanish-after-a-crash.md, bugs/BUG-017-things-show-in-the-wrong-place-and-shape-after-a-jump-then-pop-right.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-24
---

## Problem

The owner on 2026-12-24 at 21:04, after supersampling at 150 percent and back. "after the switch back, the texture issues (it spawning in wrong place and popping into the right place, cars going up and down randomly) happened a lot more often."

At 21:20, after 200 percent and back in the next launch. "at low fps, the texture issues (houses, roads, cars, etc... location snapping) happens a lot more than higher fps and after switch-back, the cars are still flashing their location way way more than without switching at all."

## Evidence

- Seen in two launches in a row, one with the code of the shared model memory and one with the fix of BUG-026 on top.
- At 20:34 the same day, with the card standing still for 180 ms every 5 s, "every stutter shifted the textures side to side before settling".
- Of the textures on the screen 0.6 to 0.9 a second got finer before a change, 1.6 at 150 percent, 2.0 at 200 percent and 1.2 to 1.4 after the way back. That is a part of the popping and says nothing of the cars.
- In the second launch models were also short of memory after the way back, BUG-027, which makes houses and roads change their step more often. In the first launch they were not, and he saw it there too.
- 2026-12-25, 09:35, the owner. "Perhaps this snapping (all objects, npcs and cars included) might share a cause with clarity pop-in (houses pop in random detail when closer, easily seen in the replays screenshots). who knows." An object's data holds the number of its detail step beside its place, at `+132`, so one recording can show whether the two come in the same frame.
- The frame rate came back to within 2 fps of what it was both times, so a low frame rate is not what is left after the change.

- 2026-12-25, 09:50 to 09:57, the launch of BUILD-034, `logs/jumps-1-20261225/`, two drives on one road with DLSS to Quality and back between them. The owner on it. "First time it was subtle but happened near ringwerks when coming back (car) The second drive was noticeable worse. The road and the entir world kept shiting sublty every now and then, the cars jumped up and down at the start (the place where i changed my graphics)."
- 2026-12-25, 11:33, the owner after the drive with BUILD-035, whose recording shows the camera and the road at each frame's own moment. "cuz the cars still jumping up and down" and "that did not fix the issue. It is not physics or step related at all I believe. I think its more road/environhment or something else." The jumps at 50 m were still in it, as they had to be, and they do come from the ground.
- 2026-12-25, 13:51, the owner. "when driving, the only issue I have is sometimes it feels like its snapping the world in half." That is what a torn picture looks like, an old frame above a line and a new one below it. **The game's pictures may tear on his machine.** Vertical sync is off in his settings, and in three launches of the day PresentMon has all but two pictures of each with a sync interval of 0, tearing allowed and shown straight from the game, `logs/tools/tear1.py`. Whether the screen's variable refresh hides it is not known. Tearing would fit the rest too, the textures that shift side to side, everything snapping at once and more of it the lower the frame rate, since a torn picture stands longer then. A recording of the frames cannot show it. **Not proven**, a drive with vertical sync on decides it.
- 2026-12-25, 13:59, the owner after that drive, with vertical sync on and 200 percent supersampling. "that did not help". So it is no torn picture. G-Sync is on too. He saved four clips of it, `logs/drive-clips-20261225/`, Of the first he says "I thought world shifted. So i took it", of the second and third "Vehicle bugs. it went up/down, back and forth", and of the fourth "def the world shifted this time." The game ran the player build 084e004, which has neither BUILD-035 nor BUILD-036.
- **The shift of clip 4 is found.** The HUD prints the car's place in every picture, `logs/tools/hudsheet.py`. In the last 4 s, 127 pictures read by eye, the car goes 0.9 to 1.1 m from one to the next, each on the screen for 33 ms. At 15.07 s, 2.8 s before he saved, it goes 1.39 m and then 0.59 m. That is 14 steps of the physics and then 6, where 10 or 11 are due, so for one picture the world stood 0.4 m too far ahead. The next largest in those 4 s is half of that.
- **It comes from long frames of the game's own thread.** In the recorded drives a frame that takes 30 to 55 ms of the processor's time, where 15 is usual, still shows the moment it began with, and the next one leaps ahead by all of it, up to 57 ms shown in a picture that stood 25, `logs/tools/snaps1.py`. Steps of over 8 ms off the screen's time come 15 times a minute as the game does it and 12 with BUILD-035, `snaps3.py`. So BUILD-035 halves the small ones and hardly touches these, which is why he saw no difference.
- **They fall at the same places in every drive.** 221 long frames in three sessions lie in 39 places of 45 m, and at least 16 of those were met again and again, `snaps2.py`. At 3471, 4864 it was 13 times in all three sessions, by up to 45 ms, and at 3598, 4845, where clip 4 has its shift, 8 times. Some also come a second apart. Neither the writes of houses, roads and plants nor the game's log goes with them. What the thread does then was recorded in the next drive and is in BUG-034.
- **Catching up gently is no way out.** Tried on two recorded drives, a clock that closes the gap over some frames takes the leaps ahead over 8 ms from 6.1 to 2.0 a minute, and the pictures that stand back go from 5.7 to 11.2. So the long frames themselves have to go.
- 2026-12-25, 14:08, the owner on clips 2 and 3. "it is 100% there. Not my car, npc cars", and "in clip 3, it was the ambulance", which is the fire truck at the side street.
- **The truck of clip 3 jumps with everything beside the road.** Points on it, on the kerb behind it and on the plants were followed from picture to picture, `logs/tools/npc3.py`. At 4.20 s all three go 4 to 5 pixels to the right in one picture where they had gone 2 to 3 to the left, and 6 to 11 back to the left in the next. The scenery far ahead and the player's own car stay as they were. So for one picture the camera and the player's car stand about 1 m behind where they should, by the way still things pass, and the car one looks at seems to jump back and forth. The truck itself drives evenly.
- **The physics stands still for some 15 ms, two to three times a minute, often twice within two seconds.** The car a frame takes is as old as usual to within 2 ms in 98 of 100 frames. In three drives of 4.9, 7.8 and 5.9 minutes it is 6 to 18 ms older in 2.2, 2.8 and 2.5 frames a minute, `logs/tools/stale1.py`. The world then goes on by 3 ms in a picture that stands 15, and by 27 to 33 in the next. That is what clip 3 shows. BUILD-035 moves a car by one step of 3 ms at most, so it hardly touched them, and its log line counts such frames as those where the physics was behind.
- **A car moved on by its own speed stands right.** Over 13,335 recorded steps at 155 km/h in the middle, 15 ms on it is 0.1 cm off where the physics had it then, and 0.3 in 99 of 100. Left where it was it is 65 cm off, `logs/tools/stale2.py`.
- **The red car ahead in clip 2 drops for one picture.** Three points on it go down by 3.1 pixels in the picture at 16.60 s and up by 1.0 in the next, where it goes down by 1.1 in those around them, and the house behind it does neither, `logs/tools/npc6.py`. That is some 8 cm at 40 to 50 m, and it fits the ground of an earlier visit at 50 m, which BUILD-036 takes away and this build did not have. The player's own car goes evenly in the last 4.7 s of the clip.
- **Clip 1 has the leap of clip 4 at a lower speed.** The car goes 0.33, 0.49 and 0.21 m in three pictures some 3.4 s before he saved, at 2964, 5834, where 15 long frames lie in the three recorded drives.
- **The drive with all the fixes, 2026-12-25, 14:44 to 14:55**, `logs/carried-1-20261225`, development build 4941545. The owner took one clip in doubt and wrote "it might have been a stutter than world shifting". It was a stutter, now BUG-034, and he names no car that jumped. 13 traffic cars came near again and all 13 old grounds were held back. The physics had stalled in 28 frames. In the 8 of them at speed the fix's own code puts the car within 1.4 mm of its place, where the game has it 56 cm off in the middle and 95 at most.

## Cause

Two are found, both in what the game itself works out, and one part is open.

- **The world moves in whole steps of 3 ms.** The camera and with it the whole world stand where one of the physics' steps left them, and nothing is worked out for the time between two. The way from one frame to the next is a whole number of steps, to within 0.006 of one in the middle, over 17,364 frames. At 13 to 15 ms a frame most show 4 or 5 steps, 12 or 15 ms, and some 6 or 7. So the world is off by 2 ms on average (rms) and by more than 5 ms in 34 and 55 frames a minute, which at 150 km/h is 8 and more than 20 cm. `logs/tools/jumps9.py`.
- **The traffic and the camera go by two clocks.** Traffic cars move with the time the game measures at the top of a frame. All of one frame agree within 0.03 ms, with no steps in it. The camera goes by the moment the physics is asked, later in the same frame. The two are 2.1 and 2.6 ms apart (rms), of which the steps alone make about 1.2. At 100 km/h 2.1 ms is 6 cm, so a car in front shakes against the road. `logs/tools/jumps11.py` and `jumps12.py`.
- **A traffic car stands at a wrong height for one frame as it comes nearer than 50 m.** Of 81 times one crossed 50 m, 7 were off by over 2 cm in the very frame that crossed it, and right again in the next, by 1.08 m at most. The two largest, 1.08 and 0.38 m, came 5 and 7 s into the second drive, where the owner saw cars jump. Off the 50 m no car was out by more than 6 cm. None changed its detail step in that frame. `logs/tools/jumps10.py`.
- **Why it stands wrong there.** Within 50 m the game drops a ray on the ground below each traffic car and sets the car on what it hits, blended in over the first 10 m, `0x9BAEA0` in `0x9B9EF0`. The ray runs on the physics' thread, so its answer comes for the next frame. The answers are kept by car at `+0x1FA0` of the world, and nothing takes one away before the car itself goes. No ray is asked for beyond 50 m, `0x9BBB34`. So a car that was near once and comes near again is set on the ground of the last time for one frame. On the Eifel's hills that is metres off.
- **Held against the recordings.** In the launch of 11:21 on 2026-12-25, `logs/steps-2-20261225/`, 8 of 44 cars that crossed 50 m jumped by over 2 cm, 0.91 m at most. In its first three minutes no car jumped by more than 7 cm at any other distance, but for the one the owner hit. For each of the seven clear ones a car of the same size had left the 50 m between 17 and 48 s before, 200 to 710 m away and 4 to 22 m higher or lower, and that height gives the jump with the distance right to 0.25 m. `logs/tools/jumps13.py` and `jumps15.py`.
- **Open is what a graphics change does.** Both were there before it. The second drive had more frames off by over 5 ms, most of them in three stretches of ten seconds, and one drive each way proves nothing. The game's log names Reflex's mode twice at startup and never after a graphics change, in seven sessions, which may only mean that it did not change. The matrices of the last frame's camera that DLSS goes by are not recorded. On 0.9.1 one frame claimed a camera movement it did not have and DLSS slid the picture along, `docs/history/what-the-c-mod-learned-on-0-9-1.md`. In the launch of BUILD-035, with a change to Quality and back, both clocks were as before after it, and the time from frame to frame was more uneven, 2.67 against 1.68 ms (rms), again on one drive each way.

Ruled out in the same launch.

- **Memory used again too early.** Nothing was written after any of 25,256 frames.
- **A change of detail as the reason a car jumps.** Houses are not looked at yet.

## Where the cars' places come from

How the physics' steps reach a frame, and why the traffic goes by another clock, is in `docs/systems/physics-and-the-frame.md`. The game reads that clock before it waits for the card and takes the player's car after.

- Nothing works out a place for the frame's own moment. The game has a switch for it, `physics_late_latching`, off and in no menu, and **it does nothing**. It moves the camera's matrix ahead at `0x9E4D5E`, and both ways out of `0x9E5001` write over that matrix right after. It would also leave the cars where they are.
- The flags `traffic_ground_snap` and `traffic_ground_snap_distance` hold the setting of traffic onto the ground. The game has a test view of its own for it, `traffic_ground_scan_debug`, "mark where the traffic snap ray misses the topmost ground surface (red = sinks, blue = floats)".

## How a place gets to the card

Read on 2026-12-25 from the 0.10.2 exe and a captured frame. Nothing of it was watched in a running game.

- Cars, people and other things drawn one by one stand in lists, built anew each frame. A list has its things at `+0x00`, 120 bytes each, and their places at `+0x18`, 132 bytes each with the place now and the place in the last frame. `0x1FA1850` takes the room for a list's things and `0x1FEEB00` writes them there. Houses, roads and plants go another way, as instances of 32 bytes that `0x20EDD50` hands to a store on the card.
- A shader takes such a thing's data from a constant buffer of 192 bytes, its place now, its place in the last frame at `+64`, some marks at `+128`, its detail step at `+132` and its bounds at `+160`. In the captured frame of the Nürburgring 2,640 draws took it from one buffer, `immediateUploadChunk0`, 256 bytes apart.
- There are two such buffers, at `+0x148` of the streaming object, with a count of frames behind the pointer at `+0x158` that picks one of the two. Whoever needs room takes it with `0x1E9FA30`, which adds to the buffer's own mark at `+0x10`, and writes straight into it. The card reads it from there.
- The start of a frame, `0x1F1C0D0`, waits until the card is done with the frame before the last. Then `0x1EA0F10` moves the count on and sets the mark of that buffer back to none. The end of the frame notes what to wait for at `0x1F1CE0F`. Two buffers and a wait for two frames fit each other, so **what is written between a frame's start and its end is safe**.
- **What is written after a frame's end is not.** It goes into that frame's buffer and is drawn by the next frame. The buffer is emptied one frame later, after a wait for the frame before, while the card may still draw the one that uses it. The next frame then writes other objects' places over it. That would show things in other places for one frame, and more the longer the card is behind. The launch of 2026-12-25 found nothing written then.
- The places are held from the camera of the same frame, and so is a thing's last place. A thing's place a frame ago less its last place now is the camera's own step, the same for all of them.
- The first start of a frame after the streaming object was made skips the move, `0x1EA1025`. A graphics change moves the count on twice, `0x1EA3F20`, which leaves it as it was. So nothing read so far says why a graphics change makes it worse.

## How to find it

Pictures every 2 s cannot show a thing that is out of place for one frame. A development build can write down two things for every frame.

- How far the buffer's mark is at the end of a frame and how far it is as the buffer is emptied. Any difference is something written in between.
- Each thing's place and its place of the last frame, as the lists have them. One that leaves for a frame and comes back was written wrong by the game. If none does while the owner sees it, the card got it wrong.
- Each write of instances with its place on the card, for houses and roads.

BUILD-034 is that build.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Pictures of the replay before a graphics change and after it in one launch, held against each other, to see whether it shows there and what moves | | agent | skipped |
| 2 | The buffers of the last frame's places, read from the game's code around the making of a renderer | | agent | done |
| 3 | A fix spec for the owner's ack | | agent | done |
| 4 | A development build that writes down what is written after a frame's end and every moving object's place, and one launch with a graphics change in it | | agent | done |
| 5 | Where the game takes the camera's and the cars' places from the physics, and a plan for places between two steps | | agent | done |
| 6 | What the game does to a traffic car at 50 m, and a plan for its height | | agent | done |
| 7 | What a graphics change adds, with the last frame's camera recorded | | agent | pending |
| 8 | The camera and the cars at the frame's own moment, BUILD-035 | | agent | done |
| 9 | A screen recording of a car that jumps, since no measured jump is left that fits what the owner sees | | agent | done |
| 10 | The same road with vertical sync off and on, to see whether the snapping is a torn picture | | agent | done |
| 11 | What the game's thread does in the long frames at the same places | | agent | done |
| 12 | The world keeps moving while the physics stalls, BUILD-038 | | agent | done |

