Empire Earth: The Art of Conquest, built from source (empire_earth_next)

This package holds the game program and the part of the game data that belongs to it: Data/db (the tables and
the rules documents), Data/lang (translations), Data/Fonts (Noto Sans CJK and its license) and Data/ai (AI scripts). The media (models, textures, sounds, music; with
Users, WONLobby.cfg and zzWONVersion.cfg) are the repository's open-media release (and, optional, the 4x textures
of open-textures-4x): unzip it into the same folder, so that its Data merges with the Data here (it holds no db or
ai of its own).

Mods holds the mods that come with the game, each off until you turn it on in Settings: Empire Earth Classic gives
the game the content of the original Empire Earth.

Choose your language in Settings > Interface, click OK and restart the game.

  Windows: EE-AOC.exe, with Data beside it.
  Linux:   ee-aoc, with Data beside it (or set EE_DATA_ROOT to the folder that holds Data).
           Use a Vulkan driver and ALSA. On Debian or Ubuntu, install libx11-6, libx11-xcb1, libxcursor1,
           libxi6 and libxkbcommon-x11-0 for X11, or libwayland-client0 and libxkbcommon0 for Wayland.
  macOS:   Empire Earth AoC.app: its Contents/Resources holds Data (db, ai, lang); unzip the media there, or put the
           whole data elsewhere and set EE_DATA_ROOT.
           The app is not signed: the first time, right-click it and choose Open (or run
           xattr -dr com.apple.quarantine "Empire Earth AoC.app").

The game keeps its settings in config.yaml beside the program (it creates the file).

When the game stops itself because of an error, it writes a text file, crash-DATE-TIME-NUMBER.txt, in the folder that holds Data (or in your
settings folder when it cannot write there). Some crashes leave none. The file stays on your computer; the game sends it nowhere. It has the
game's version, your system, what went wrong and the last counts of the game log, and no chat or player names. To report
a crash, read it and attach it. The game keeps the ten newest.
See the repository's README for how the data is built.
