ACEvoPerf, a performance mod for Assetto Corsa EVO 0.10

Install
  1. Close the game.
  2. Copy dstorage.dll and the folder acevoperf into the game's folder, the one
     with AssettoCorsaEVO.exe in it. Replace dstorage.dll when Windows asks.
  3. Start the game.

  You had ACEvoPerf 0.4 or older? Delete the files in the game's folder whose
  names begin with acevo_. Nothing uses them any more.

Uninstall
  Delete the folder acevoperf. That is all. The dstorage.dll that stays does
  what the game's own does and nothing else.

Settings
  Every fix is on. To switch one off, open acevoperf.toml in this folder with a
  text editor and put false behind its name. It counts from the next start.

After an update of the game
  The update may put the game's own dstorage.dll back, and then the mod is off.
  Copy ours in again. Where the mod does not know the new version of the game it
  stays off by itself and tells you once.

Something is wrong?
  Look into acevoperf.log in this folder, and tell me at
  https://github.com/ecstra/ACEvoPerf/issues
