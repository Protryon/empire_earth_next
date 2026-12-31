## Install the desktop game

Use a legal copy of Empire Earth and The Art of Conquest. You need one game package and the
[media ZIP](https://github.com/Protryon/empire_earth_next/releases/download/open-media-bf3053b49/ee_open_media-bf3053b49.zip)
(359 MB). The browser version at https://play.eenext.workers.dev/ needs no installation.

1. Extract the package for your computer to a new, writable folder. Skip the source code,
   debug and PDB archives. The package already includes Data/db, Data/lang, Data/ai, fonts and Mods.
2. Extract the contents of ee_open_media-bf3053b49.zip into the folder listed below.
   **Merge the Data folders** so that Data/Models and Data/Textures sit beside Data/db.
   If you see Data/Data or an ee_open_media folder inside the game, move its contents up one level.
3. Start the game. Choose Game Settings > Interface > Language, press OK and restart to switch languages.

### Windows x86-64

Extract the media beside EE-AOC.exe. In File Explorer, use Extract All and choose the folder
that contains EE-AOC.exe as the destination. Double-click EE-AOC.exe.

### Linux x86-64

Extract the .tar.gz and open the resulting ee-aoc folder. Put the media beside the ee-aoc executable.
From the directory containing both downloads, you can run

    tar -xzf EE-AOC-*-linux-x86_64.tar.gz
    unzip -n ee_open_media-bf3053b49.zip -d ee-aoc
    cd ee-aoc
    ./ee-aoc

Use a Vulkan driver and ALSA. On Debian or Ubuntu, X11 needs libx11-6, libx11-xcb1, libxcursor1,
libxi6 and libxkbcommon-x11-0. Wayland needs libwayland-client0 and libxkbcommon0.

### macOS on Apple Silicon

Extract the app ZIP first. The app is unsigned. In Finder, use Show Package Contents on
Empire Earth AoC.app and open Contents/Resources. Merge the media into Resources.
To keep both sets of files, run this from the folder containing the app and the media ZIP

    unzip -n ee_open_media-bf3053b49.zip -d "Empire Earth AoC.app/Contents/Resources"

Open Empire Earth AoC.app. If macOS blocks it, only continue if you trust the download. Follow
[Apple's instructions for opening an unsigned app](https://support.apple.com/guide/mac-help/mh40616/mac).

### Optional textures and online play

The original textures work without further downloads. For higher resolution, extract the
[4x texture ZIP](https://github.com/Protryon/empire_earth_next/releases/download/open-textures-4x-cb74e27/ee_textures_4x-cb74e27.zip)
(1.3 GB) into the same destination as the media. Check for Data/Textures-4x, choose 2x Upscale
or 4x Upscale in Game Settings and restart.

For multiplayer, use the same build, game data and mods. BUILD.txt lists the version and commit.
Choose Multiplayer > Play as Guest. A desktop host playing with browsers must select Browser crossplay.
Random maps support up to 16 players. Use Players 9–16 to reach the second page and choose a Huge or
Gigantic map for a full room. A crossplay match requires at least two human players.
The included Empire Earth Classic mod starts disabled.

The game creates config.yaml in the game data root. You can also set EE_DATA_ROOT to an absolute
path containing the complete Data and Users folders. Keep a backup of Data/Saved Games when updating.

If the game writes a crash-DATE-TIME-NUMBER.txt report, review it before attaching it to a bug report.
It stays on your computer in the data root or settings folder. The game keeps the last ten reports.
