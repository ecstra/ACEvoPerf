# Contributing

Thanks for wanting to help. ACEvoPerf runs inside the game's own process, so a small slip can crash someone's race. Most of what follows is there to stop that.

## Reporting a problem

Open an [issue](https://github.com/ecstra/ACEvoPerf/issues) and tell me:

- your graphics card, processor, RAM and resolution
- your graphics settings, and whether you play in VR or on triple screens
- the version of the mod and of the game
- where it happened, and what you saw before and after
- your fps with and without the mod, if it is about speed

You can attach `acevoperf.log` from the folder `acevoperf` in the game's. The mod keeps your user name and your folders out of it.

If you know that the game does the same without the mod, say so. Then it is one for Kunos.

## Suggesting a fix

Talk to me in an issue before you write a lot of code. I may already be on it, or have tried it and thrown it out.

A fix has a good chance if it

- helps on any card, at any resolution and any setting, and not on one machine alone
- looks the same as the game does without it, since nobody should notice the mod but for the speed
- is something a player cannot get by changing a setting in the menu
- comes with numbers from before and after

## Working on the code

| Page | What is in it |
|---|---|
| [Architecture](docs/architecture.md) | How the mod works and what the crates are for |
| [Adding a fix](docs/adding-a-fix.md) | A small fix from its folder to its line in the settings file |
| [Building and testing](docs/building-and-testing.md) | The build commands, the checks, the test build and how to measure |

## Rules for code inside the game

- Check the version of the game and the exact bytes before you change anything. If either is off, write one line to the log and leave the game alone.
- Whatever the game calls answers at once. It never waits for a lock the game may hold, and a panic falls back to what the game does on its own.
- Never find out whether memory is readable by reading it. Ask Windows.
- `unsafe` stays in `loader`, `engine`, `game` and the hooks, one operation to a block, each with a `SAFETY` comment that says why it holds.
- No `unwrap`, `expect` or indexing outside of tests.

## Before you open a pull request

- Run the [checks](docs/building-and-testing.md#checks). New behaviour needs a test, and a bug fix needs one that fails without it.
- Start the game with your build, and say in the pull request what you tried, on which hardware, and what the log said.
- Keep it to one thing for each pull request.
- Commit messages are one line that says what changed for the player or the code, and start with `added:`, `fixed:`, `improved:`, `updated:` or `removed:`.
- Never add files from the game, logs of a session, or anything with a user name in it.

## Licence

ACEvoPerf 0.5 and later is under the [GPL version 3](LICENSE), with the extra permission in the [readme](README.md#licence). By sending a change you agree that it goes out under the same terms.
