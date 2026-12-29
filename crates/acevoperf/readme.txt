ACEvoPerf, a performance mod for Assetto Corsa EVO 0.10

Install
  1. Close the game.
  2. Copy dstorage.dll and the folder acevoperf into the game's folder, where
     AssettoCorsaEVO.exe is. Replace dstorage.dll when Windows asks.
  3. Start the game.

  Coming from ACEvoPerf 0.4 or older? Delete all files in the game's folder
  that start with acevo_. They are not used any more.

Uninstall
  Delete the folder acevoperf. That's it. The dstorage.dll that stays behind
  works just like the game's own.

Settings
  Everything is on by default. To turn a fix off, open acevoperf.toml in this
  folder with a text editor, change its true to false and restart the game.
  To reset, delete acevoperf.toml. The mod writes a new one on the next start.
  If there is a mistake in the file, a message tells you which line it is. That
  line is skipped and everything else works as usual.

After a game update
  An update can put the game's own dstorage.dll back, which turns the mod off.
  Just copy ours in again. If the mod doesn't support the new version yet, it
  stays off and tells you once.

Something wrong?
  Open an issue and attach acevoperf.log from this folder:
  https://github.com/ecstra/ACEvoPerf/issues
