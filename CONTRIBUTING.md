# Contributing

## Report a bug

First check whether it also happens without the mod. To do that, move the `acevoperf` folder out of the game's folder. If the problem is still there, it's a bug in the game, so please report it to Kunos.

Otherwise [open an issue](https://github.com/ecstra/ACEvoPerf/issues/new/choose) and pick **Bug**. Attach `acevoperf.log` and `acevoperf.previous.log` from the `acevoperf` folder. The mod removes your user name and the path of your user folder from them.

## Report how it runs

[Start a discussion](https://github.com/ecstra/ACEvoPerf/discussions/new?category=how-it-runs) under **How it runs** and tell how the mod does on your PC, also when everything works. AMD and Intel graphics cards, Linux and VR headsets are the least tested.

## Suggest a fix

Please [tell me your idea](https://github.com/ecstra/ACEvoPerf/discussions/new?category=ideas) before you write a lot of code. I may already be working on the same thing, or have tried it.

A fix should

- help on every graphics card, at every resolution and with any settings
- look at least as good as the game does without it
- do something that no setting in the game's menu does

Measure the game with and without it, and include the numbers.

## Work on the code

Start with the [developer documentation](docs/README.md). Development happens on the `0.5` branch, so branch from there.

The mod runs inside the game's process, so a mistake can crash the game. Code that touches the game has to follow these rules.

- Check the game version and the original bytes before you patch anything. If they don't match, log one line and leave the game alone.
- Return from hooks quickly. Never block on a lock the game might hold.
- Catch panics in hooks and fall back to the game's own behaviour.
- Use the wrappers in `engine::process` to read memory that might be invalid. Even a handled access violation makes the game stutter.
- Only use `unsafe` in the modules listed in `crates/acevoperf/tests/layout.rs`, with one operation per block and a `SAFETY` comment.
- Don't use `unwrap`, `expect` or unchecked indexing outside tests.

## Open a pull request

Keep each pull request to one change and open it against `0.5`. Run the [checks](docs/building-and-testing.md#checks) first. New behaviour needs a test, and a bug fix needs a test that fails without it.

Try your build in the game. In the pull request, say what you tested and on which hardware, and paste the log lines your change writes.

Write each commit message as a single line that starts with `added:`, `fixed:`, `improved:`, `updated:` or `removed:`.

Don't commit game files, recordings or anything that contains a user name.

## Licence

ACEvoPerf 0.5 and later is licensed under the [GPL version 3](LICENSE) with an [additional permission](docs/licence.md). By opening a pull request you agree to license your work under the same terms.
