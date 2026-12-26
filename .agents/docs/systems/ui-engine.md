---
name: ui-engine
kind: doc
description: the Cohtml essentials a UI fix needs, selector matching and invalidation costs, the view rotation and the hazards
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
---

# UI engine

Everything here was learned on 0.9.1 with Cohtml 1.61.0.3, so each fact needs rechecking on 0.10,
whose patch notes claim UI responsiveness and HUD hover stutter fixes.

## The library

- The menus, the HUD and the car displays are HTML documents rendered by Coherent Gameface,
  `cohtml.WindowsDesktop.dll` with V8 9.4.146 and the Renoir renderer, plain DLLs next to the exe.
- The exe imports one entry point, `Library::Initialize`, and reaches everything else through
  vtables. Gameface can be updated without the exe changing, so a patch to it needs its own check.
- Cohtml and V8 are static imports mapped before the mod loads, and a same name proxy of either was
  judged not to work. Import table hooks already reach every function.
- On 0.9.1 there were four views, the menu and HUD view and three car display views.
- Cohtml makes no threads. It hands resource work (type 0) and style and layout work (type 1) to the
  game through `OnWorkAvailable(userData, type, family)`. The game posts a job, and its frame thread
  runs queued jobs while it waits at the UI frame end, so the frame waits for the whole UI job.
- `View::AddInitialScript` (slot 61) runs a script before every new document's own scripts, which is
  how page fixes went in without replacing a file.

## Pictures

Read on 2026-12-24 from the 0.10.2 exe, the game's pages and the engine's documentation.

- The game answers the engine's asking for a file at `0xE5CB00`. A picture that ends in `.texture` becomes a texture of the game's in the texture pool, handed to the engine as a user image. `/thumbnail/<car>/<view>` stands for a file under `content\cars\<car>\generated\thumbnails`, 1 MB each.
- A picture asked for waits in a list of the game's, `+0x168` or `+0x178` of its resource handler, until its texture is loaded. The frame's pump at `0xE77600` then adds the texture to the list of those handed over, `+0xA0` with its count at `+0xA8`, and gives it to the engine. That list holds the texture until the engine says the picture is gone, `0xE5F2F0`. The engine's word that a request was dropped, `0xE5BC90`, only writes a debug line, so a picture still waiting stays in the list.
- The car selection's thumbnails go another way. As the page asks for the list of all models, `requestModels` at `0x169DCC0`, the game loads one for each into a store of its own, `ThumbnailLoadCommandMulti`. The store is a map at `+0x580` of the interface object with its count at `+0x588` and its lock at `+0x590`, filled at `0xE6F260` and emptied whole at `0xE722A0` by `ThumbnailClearCache`, whose handler is `0x7D74C0`. The game sends that at the start of a session, `0x16D0CC5`, and at the answer of a multiplayer server, `0x1719320`. Free roam starts at `0x16D45B0` without it, BUG-022.
- Every world, the menu's showroom among them, begins to load in `0x7DCCF0`, a function of the object that also handles those commands. Its main loop, `0x79D200`, runs the commands that came in at `0x79E16C` and starts the load at `0x79E355`, one after the other on one thread. The mod's `acevo-car-pictures` stands at the first call of the load, `0x7DCD6B`, through `car_pictures` in `acevo-hook`, and has the game empty the store there where it has any picture.
- A garage of free roam has the same car selection, `VehicleSelectionPage`, and the map of free roam asks for all car models too, so both fill the same store. Nothing of the game's empties it on the way back to the drive, BUG-042.
- The game tells the menu which screen to open through `0x7D76A0`, a function of the object that also handles the commands above. The map and the pause menu go back to the drive without it, by the page's own script.
- Every page that has loaded is told to `0xE5C5F0`, which keeps its address at `+0x130` of the view's listener and at `+0x112` whether it has `/hud.html` in it. `0xE5C900` does the same as a page is asked for. Both run on a helper, since a job runs the engine's frame, `0xE6FE50`, and not the main loop.
- **The menu's own code is readable**, `uiresources\js\components.js` in the package, 58,000 lines with their names. `acevo-tools pkg extract` takes it out.
- The menu tells the game its state as it changes a page, `UIMenuState`, before it shows the page. The game copies it at `0x881DD7`, and the state has the page's name at `+0x98`, such as `freeroam-map`, `pause` or `garage-freeroam`.
- The request for all car models has the game load their pictures one after the other in the main loop, `0x7D67A6`. The map makes that request too, for a list that nothing reads. Since BUILD-050 the loading is left out while the page is the map's.
- A page asks for such a picture by the car's number, `/thumbnail/<number>/<view>`. The game has a way that loads one when it is asked for, `0xE5DA8D`, and one that looks in its store alone, `0xE5FFB0`. Which of the two the picker's pictures take is not proven, so the picker keeps getting its store filled.
- Since BUILD-050 the mod stands at the keeping, `0xE5C6BD`, and leaves a note where it is the driving screen. The main loop has the game empty the store in its next frame, at the call `0x79E3AA`.
- The engine drops pictures no page uses any more by itself. The game sets its limit at 1,024 pictures or 32 MB of them, and past it the engine goes down to 256 pictures and 8 MB. The store is at `+0x2B0` of the `System`, with the count of unused pictures at `+0xE8` of the store and their bytes at `+0x100`.
- `System::ClearCachedUnusedImages` drops all unused pictures at once. It is the sixth function of the table, `+0x28`, `0x45CE00` in the engine with the build stamp `0x675439C7`, found through the engine's own debug command of that name. The documentation lists the functions in another order, and the seventh makes a renderer. The game calls it at `0xE826D6` as the main view is unloaded and at `0xE8016C` as a car's displays are taken away.
- The interface object has the resource handler at `+0xE8`, the library at `+0xF0` and the `System` at `+0xF8`, set at `0xE7A48E` and `0xE7A5DA`. `System::Advance` runs once a frame at `0xE6FEB3`, the seventeenth function of the table. The engine's functions may be called from any thread but never from two at once.

## The view rotation

- `GameUi::PostFrame` advances and paints every view every frame only in the main menu showroom and
  in pause or a stopped replay. Otherwise it updates one view a frame in turn, the main view and the
  car displays.
- So the HUD and every menu opened in a session ran at a third of the frame rate, with input up to two
  frames late. On the HUD this put a 1 ms ripple on every third frame at the Red Bull Ring GP, and
  keeping the main view every frame removed it for 0.02 ms a frame.

## Selector matching

- Rules are filed by the first simple selector of their rightmost compound. Rules starting with a
  tag, an id or anything but a class land in one list the full matcher runs over for every element,
  2,142 rules on 0.9.1.
- Matching a tag against a custom element (the `ks-` elements) copied and upper cased the element's
  name on every compare.
- Complex selector styling is on and 88.6 percent of the rules need it, since Cohtml counts the
  descendant combinator as complex.
- An interaction restyle cost about 50 to 60 µs per element on the page.

## Invalidation

- A selector part with `:hover` or `:focus` that matches an element with the state ignored flags it
  as state dependent, and every hover change restyles each flagged ancestor's whole subtree. The
  game's generic `div:hover`, `div:focus` and `.component-body:hover` parts flagged nearly every
  container, so one hover restyled 1,100 to 1,300 elements for 50 to 65 ms.
- With any sibling combinator rule in the page, a change walks every later sibling whatever changed.
- Removing a child invalidates the parent's whole subtree. A hidden HUD part restyled 879 nodes for
  21 to 24 ms when it went away.
- Every document load reads and parses the 1.2 MB of stylesheets again, while the 2.3 MB script
  bundle is read once.
- Layout reads such as `getBoundingClientRect` never force a layout in Gameface. They return the last
  solved values.

## Hazards

- The view only advances while the game window is active. When another window takes activation the
  UI clock stands still and no frame callback runs until a real input event reaches the window, which
  reads as a frozen menu.
- The V8 sampling profiler, started through the inspector, crashes the game within seconds.
- A script left running across a page change can throw every frame and jam the UI, so injected
  scripts must stop themselves when their page goes away.
- Inside pages `performance.now()` is frozen for the whole frame.

Sources are the C++ mod's brain, `docs/systems/responsive-ui.md`,
`docs/research/ui-lag-deepdive-2026-09-14.md`, `docs/research/ui-lag-hunt-2026-09-06.md`,
`docs/research/responsive-ui-rounds-2026-09-15.md` and `memory/handled-faults-stall-the-game.md`.

