---
name: session-leak
kind: doc
description: the reference cycle that kept every finished session in memory on 0.9.1, how the C++ fix broke it, and how to check 0.10
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
---

# Session leak

Everything here was learned on 0.9.1, so each fact needs rechecking on 0.10. Plain 0.10.1 no longer
dies on reloading the game, tracks or cars, so this may be fixed natively, but only a heap reading
across identical visits can show it.

## The cycle

- Every session, a practice or the menu, runs on a `LocalServerConnection` made with
  `std::make_shared`.
- The connection embeds a `LocalGameServer`, which owns the session's game mode and deletes it in its
  destructor.
- The game mode's base, `RemoteGameMode`, keeps its connections in a `std::vector` of
  `std::shared_ptr`. So the connection owns the game mode and the game mode owns the connection.
- `GameServerConnectionManager` lets go of a finished session when the next one connects, and the
  cycle then keeps the connection, its scene description, weather service, physics body and game
  mode alive until the process ends.
- The connection's `enable_shared_from_this` pair and the server's own list of connections are weak
  and play no part.

## What it cost

- About 57 MB of live heap per Red Bull Ring visit, a practice plus the menu session after it, with
  no levelling off over seven visits. The parsed track scene was kept three times per visit.
- Fifty visits would hold about 3 GB. Video memory stayed flat.

## How the old fix broke it

- It hooked the one call to the connection's make_shared inside the local server connect and added
  one weak reference to each new connection, so its control block stayed readable.
- At each connect on the game thread it freed every earlier connection whose use count was 1 and
  whose own game mode's list held it. It took the count from 1 to 0 with a compare and exchange,
  cleared the list entry, then ran the control block's destroy and delete as a last `shared_ptr`
  would.
- Every read of a game mode was checked readable with the system first, since a caught fault still
  stalls the game in its crash logger.
- The manager still held the previous session at each connect, so each free came one load late.
  Frees took 0.2 to 32.4 ms, and heap growth fell to about 5 MB a visit, which was never named.
- It relied on only the game thread touching a finished session. Freeing one connect later would have
  closed one race at the cost of holding 50 to 200 MB through each load, and was not done.

## Rechecking on 0.10

- The test that found it was seven identical visits with the live heap read in the settled menu
  after each. A flat heap means the leak is gone.
- Free roam is a new kind of session the old fix never saw.

Sources are the C++ mod's brain, `docs/systems/session-leak-fix.md`,
`docs/research/session-leak-census-2026-09-16.md` and
`decisions/DEC-023-the-session-free-stays-immediate.md`.

