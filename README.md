# empire_earth_next

*Empire Earth: The Art of Conquest* (Stainless Steel Studios / Sierra, 2002), rebuilt from source for today's
machines. It is still the same classic game, and we keep improving it.

The project began from the community's source reconstruction of the game, in C++. It has since been ported to Rust as a
whole. It runs on Windows, macOS and Linux from a single codebase.

This repository contains no game data from the original release. You need a legal copy of the game to play.

## [Play in your browser](https://play.eenext.workers.dev/)

Open the game with WebGPU or WebGL 2. The browser uses the desktop game's Iced menus and
in-game controls. On a phone, rotate to landscape for more room.

- **Play solo** by choosing **Single Player**, **Play Random Map**, then **Start Game**.
  The browser generates the map on your device using the desktop map scripts and setup rules.
  Classic is the default computer opponent.
- **Play with friends** on desktop or in a browser. In **Multiplayer**, select **Play as Guest**
  or log in. One player chooses **Host Game**. A desktop host checks **Browser crossplay**.
  Each guest joins and selects **Ready**. Everyone needs [matching builds and game data](tools/wasm/README.md#desktop-internet-lobby).
  Game and host names are public, even for password-protected games.
- **Random maps** support up to 16 players. The population limit is shared across all players.
  It defaults to 2,000 and can be raised to 10,000 in Game Setup.
- **Go fullscreen** with Alt+Enter or select **Display: Full Screen** in **Game Settings**.
  Esc leaves fullscreen. F11 toggles fullscreen in menus. In a match, F11 cycles through the game clock, FPS and hidden clock.

Original textures stream by default. Choose **2x Upscale** or **4x Upscale** in **Game Settings** for higher resolution textures.
To change languages, select **Interface** → **Language** in **Game Settings**, press **OK**, then reload.
Saves stay in this browser on this device. Enable autosaves under **Interface** in **Game Settings**.
See the [web client guide](tools/wasm/README.md) for controls and save transfers.
The [Cloudflare workflow](.github/workflows/wasm.yml) tests and deploys the game and lobby from `main`.

## Download and install

The [rolling release](https://github.com/Protryon/empire_earth_next/releases/tag/rolling) contains the latest
tested desktop packages from `main`. You need **one package and the media ZIP**. The browser version downloads
what it needs as you play.

| Download | Where to extract the media | How to start |
|---|---|---|
| [Windows x86-64](https://github.com/Protryon/empire_earth_next/releases/download/rolling/EE-AOC-main-windows-x86_64.zip) | Beside `EE-AOC.exe` | Double-click `EE-AOC.exe` |
| [Linux x86-64](https://github.com/Protryon/empire_earth_next/releases/download/rolling/EE-AOC-main-linux-x86_64.tar.gz) | Inside the extracted `ee-aoc/` folder | Run `./ee-aoc` there |
| [macOS Apple Silicon](https://github.com/Protryon/empire_earth_next/releases/download/rolling/EE-AOC-main-macos-arm64.zip) | Inside `Empire Earth AoC.app/Contents/Resources/` | Open `Empire Earth AoC.app` |

1. Extract the game package into a new, writable folder. It includes the rules, translations, AI, fonts and mods.
2. Download the [media ZIP](https://github.com/Protryon/empire_earth_next/releases/download/open-media-bf3053b49/ee_open_media-bf3053b49.zip)
   (359 MB). Extract its **contents** into the location above. **Merge** the two `Data` folders. Keep the existing
   files. You should see `Data/db`, `Data/Models` and `Data/Textures` side by side, with `Users` next to `Data`.
   If you see `Data/Data`, move the contents of the inner folder up one level.
3. Start the game with the original textures. For 2x or 4x, extract the
   [optional 4x ZIP](https://github.com/Protryon/empire_earth_next/releases/download/open-textures-4x-cb74e27/ee_textures_4x-cb74e27.zip)
   (1.3 GB) to the same location. Look for `Data/Textures-4x`, select the texture size in **Game Settings** and restart.

The [package guide](.github/release/README.txt) includes commands for Linux and macOS, graphics requirements and
instructions for the unsigned Mac app. For multiplayer, compare `BUILD.txt` in each package. All players need
the same commit, data and mods. To update, back up your saves and extract the new package into a fresh folder.

## Goals

- **The same classic game, made better.** The epochs, the units, the civilization builder, the scenarios and the
  feel of a 2002 RTS all stay. Within that, we fix what was broken, smooth what was awkward and improve what was
  weak, such as the computer players. Changes come in small steps, so the game stays playable the whole way.
- **Clean code.** At the start there were about 584,000 lines of C++ in 1,487 files; now there are none. Much of the
  Rust still has the shape of the C++ it came from, and that is what we are changing now. The aim is a codebase people
  can read and change with confidence.
- **Tested.** Changes land on [`main`](docs/PORTING.md#branches-and-the-flow-of-work) after validation.
  The full suite includes
  - seeded games that must play out exactly as before;
  - recorded game states that must still match;
  - saved games that load back identically;
  - live tours of the menus, the editor and a match;
  - a full game between two computer players;
  - a LAN game through the lobby.

  The game is deterministic, so any change in behaviour shows up and has to be explained.
- **Moddable.** The game's rules are data. The unit and tech tables, combat, the epochs, the civilization powers
  and the computer players' personalities are plain text files (CSV and YAML) that you can edit. The computer
  players are Lua scripts. Mods are folders of Lua in [OpenEE64](https://github.com/Empire-Unearthed/OpenEE64)'s
  format ([docs/MODS.md](docs/MODS.md)). Several of the original's fixed limits are lifted.
- **Portable and open formats.** One program per platform, with no registry, no installer and no old DLLs. Models
  are glTF, textures are PNG, and settings live in one `config.yaml`.

There is no aim to stay compatible with the original's data files, saved games or online play.

## Where it stands (December 2026)

| Platform | State |
|---|---|
| Browser (WebAssembly) | Up to 16 players online with browsers or desktop clients. Solo and multiplayer games can include Classic or Age of AI opponents. 13 random map generators, 15 starting epochs and 11 interface languages. |
| Windows x86_64 | Plays: the menus, random maps, games against computer players, LAN games through the lobby, the scenario and campaign editors, the civilization builder. |
| macOS (Apple Silicon) | Plays: the menus, the lobby, games against computer players. |
| Linux x86_64 | Builds and runs; it runs the headless test games. Play with the real data is less tried. |

- **Data:** `data/db` (the tables and rules), `data/lang` (translations) and `data/ai` (the computer players) are in this repository.
  The models, textures, sounds and music come from the newest `open-media-*`
  [release](https://github.com/Protryon/empire_earth_next/releases), the optional 4x textures (1.3 GB) from the newest
  `open-textures-4x-*`. `tools/fetch_data.py` finds both.
- **Computer players** include Classic, a Lua port of the original game's computer player, and Age of AI,
  a port of Grille's [Empire Earth: Age of AI](https://github.com/Grille/Empire-Earth-Age-of-AI).
  Random picks between the two.
- **Movies:** none. The game skips them, as the original did when a movie file was missing.
- **Online** games use the [Cloudflare lobby](tools/wasm/README.md#desktop-internet-lobby) by default
  on new desktop installs. Its **Play as Guest** button works without an account.
  If an older `config.yaml` has `server: ""` under `lobby`, remove that line
  to use `https://play.eenext.workers.dev/`. An empty server keeps LAN-only play. You can also specify
  a self-hosted `ee_lobby_server`. LAN and Direct Connect games use a lobby that the host runs in the game.
- **UI:** every screen is drawn with [iced](https://iced.rs). The original's toolkit is gone, and an old `ui_iced` block in
  `config.yaml` has no effect.
- **Bugs:** known ones are tracked in the [issues](https://github.com/Protryon/empire_earth_next/issues). Wide
  screens, for example, still show parts of the old 4:3 layout in places.

## Playing it

Random maps support **16 players** on desktop and in the browser. Try **Huge** or **Gigantic** and
raise the **Game Unit Limit** to give each player room to grow.

- In **Single Player > Play Random Map**, all 16 slots are visible at once. Change **Closed** to
  **Computer** to play against up to 15 opponents. Click your color swatch to choose a color.
  Computers get the remaining colors.
- In **Multiplayer**, leave seats open for friends or set them to computer players on either page.
  Desktop LAN and Internet hosts can choose 16 player seats, or 8 with room for observers.
  [Browser crossplay](tools/wasm/README.md#play-another-browser-or-desktop-player) supports
  2 to 16 human players, with computers filling any remaining seats you choose.

Choose **Settings > Interface > Language**, click **OK**, then restart. You can also set the top-level
`language` key in `config.yaml` (for example, `language: de`). Missing translations use English.
See the [translation guide](docs/TRANSLATIONS.md) for available languages and instructions for adding a pack.

The game is one program plus one `Data` folder. Part of `Data` comes from this repository: `data/db` holds the
tables and rules, `data/lang` the translations and `data/ai` the computer players. Setup fetches the fonts.
The media comes from this repository's [releases](https://github.com/Protryon/empire_earth_next/releases), and
`tools/fetch_data.py` downloads it for you. The optional 4x textures add 1.3 GB.

### Building from source

If you prefer to compile the game, the setup scripts below also download and unpack the media.
For published binaries, follow [Download and install](#download-and-install).

**Windows.** From a fresh clone, one command checks the requirements under [Building](#building) (and installs
what is missing with winget), fetches the pinned fonts, builds the game, and pulls the media
releases:

```
git clone https://github.com/Protryon/empire_earth_next && cd empire_earth_next
python -I setup.py                          # add --check to only report what is missing, --no-install to not install
set EE_DATA_ROOT=%CD%\build\data-root       # cmd; PowerShell: $env:EE_DATA_ROOT = "$PWD\build\data-root"
build\game\EE-AOC.exe
```

`setup.py` also takes `--no-data` (do not download the media), `--4x` (also the optional 1.3 GB textures),
`-j N`, and `--play-dir DIR` (a stand-alone play folder). The manual steps:

1. Install the requirements in [docs/DEVELOPING.md](docs/DEVELOPING.md#building): LLVM, the Visual Studio 2022
   Build Tools, Rust, Python 3.12 and 7-Zip.
2. Install the GitHub CLI (`winget install GitHub.cli`, then `gh auth login`); `fetch_data.py` uses it.
3. Then run:

```
git clone https://github.com/Protryon/empire_earth_next && cd empire_earth_next
python -I tools/fetch_posix.py fonts fonts-cjk   # the built-in fonts
python -I tools/build_game.py -j 10         # -> build\game\EE-AOC.exe, EE-SIM.exe
python -I tools/fetch_data.py               # the media (add --without textures-4x to skip the 1.3 GB)
set EE_DATA_ROOT=%CD%\build\data-root       # PowerShell: $env:EE_DATA_ROOT = "$PWD\build\data-root"
build\game\EE-AOC.exe
```

`fetch_data.py` also makes `build/data-root`: its `Data` is a link to `data/` (the repository's db, lang and ai plus
the media), beside the `Users` folder and the `.cfg` files. The game's settings (`config.yaml`) and logs land there.

**macOS (Apple Silicon) and Linux.**
1. Install the requirements in [docs/DEVELOPING.md](docs/DEVELOPING.md#linux-and-macos). On a Mac: `brew install
   python@3.12 rustup`, then `rustup-init -y`.
2. Then run:

```
python3.12 -I setup.py                       # checks/installs the tools, fetches data, builds the game
```

or the manual steps:

```
python3.12 -I tools/fetch_posix.py fonts fonts-cjk
python3.12 -I tools/xbuild.py game -j 8      # -> build/xbuild/<target>/game/ee-aoc (macOS: also Empire Earth AoC.app)
python3.12 -I tools/fetch_data.py
EE_DATA_ROOT=$PWD/build/data-root build/xbuild/<target>/game/ee-aoc
```

`<target>` is `macos-arm64` or `linux-x86_64`.

For a [profile-guided build](docs/DEVELOPING.md#profile-guided-builds), install matching LLVM tools and
run `python3.12 -I tools/xbuild.py game --pgo` after fetching the data. Versioned desktop releases do this
automatically. Rolling builds skip training.

`setup.py` uses Homebrew on macOS and apt on Debian/Ubuntu; `--no-install` only reports missing packages.

**Staying up to date:** `git pull`, build again, and run `tools/fetch_data.py` again. It downloads only the media
parts that have a newer release. The tables, rules and computer players come with `git pull`.

Or one command:

```
python -I update.py                         # git pull, refresh the pinned fonts, rebuild, fetch changed media
```

`update.py` pulls the current branch from its upstream (merge, never rebase), fetches the pinned fonts,
refreshes `build/open_data/tree` when it exists, rebuilds, and downloads only the media release parts that
are newer than the ones already in `data/`. Use `--no-pull`, `--no-toolchain`, `--no-build`, `--no-data`, `--4x`,
`--remote NAME` and `--branch NAME` to narrow it.

The game's settings (`config.yaml`) and its logs are written to `build/data-root`.
`python -I tools/make_play_dir.py C:\EE-play --data build/data-root` makes a stand-alone folder to play from.

`python -I tools/update_play_dir.py C:\EE-play` refreshes an existing play folder with the current build (exe, pdb,
`Data/db`, `Data/lang` and `Data/ai`) while preserving its `config.yaml` and `Data/ai/ageofai/settings.lua` (the LLM key). Use
`--data` to refresh the media too.

## Modding

A mod is a folder in `Mods`, beside `Data`. The **Mods** tab of the game's settings turns it on.
[docs/MODS.md](docs/MODS.md) says what a mod can change and how. One comes with the game: *Empire Earth Classic*, the
content of the original game ([docs/CLASSIC_MOD.md](docs/CLASSIC_MOD.md)).

To change the game itself, edit the files under `data/db`, `data/lang` and `data/ai`; the game reads them directly the next time it starts.
- **Rules documents:** `combat.yaml`, `gameoptions.yaml`, `civbuilder.yaml`, `civpowers.yaml`,
  `aipersonalities.yaml` and `epochs.yaml`.
- **Game tables:** units, techs, effects and the rest, in CSV and YAML.
- **Computer players:** each one's Lua script, plus `ais.json`, the manifest the lobby's choices come from.

The formats are described in `docs/DATA_FORMATS.md` and `docs/MODEL_FORMATS.md`, the computer players' Lua interface in
`docs/Ai/AI_LUA_PLAN.md`.

### LLM (Age of AI)

The "Age of AI" computer player can speak with an LLM. Its transport and persona are configured in
`data/ai/ageofai/settings.lua` (the `[llm]` block); the per-player persona is dealt in `data/ai/ageofai/personas.lua`.
To run a local LLM server for it (or point it at a hosted one), use the helpers in `tools/llm/`:

```
python -I tools/llm/setup_llm.py             # download/configure a local model (see the script's -h)
python -I tools/llm/run_llm.py              # run the local server the game talks to
```

`tools/llm/setup_llm.bat` / `setup_llm.ps1` and `run_llm.bat` / `run_llm.ps1` are the Windows wrappers. The game
itself needs no extra flags; with `ai.scenario_engine: "ageofai"` (or `EE_AI_ENGINE=ageofai` for testing) the
computer players use it.

## Reporting bugs and contributing

Bug reports are very welcome: open an [issue](https://github.com/Protryon/empire_earth_next/issues). Include:
- what you did and what you saw (a screenshot helps a lot);
- your platform and screen size;
- the game's log from that session.

Each game writes a log, `Logs/game-<date>-<time>.log`, in the data root (`build/data-root` if you followed the steps
above). It records every player's state through the game, and anything you type in the chat. `python -I
tools/game_log.py` summarises the newest one.

To work on the code, start with [docs/DEVELOPING.md](docs/DEVELOPING.md): the build, the data pipeline, the
headless simulation and the test tools. Changes are merged only after the checks above pass; `CLAUDE.md` lists
them. Keep one concern per change. History is merged, never rebased.

## Documentation

| Document | What it covers |
|---|---|
| [docs/DEVELOPING.md](docs/DEVELOPING.md) | building, data, Linux and macOS, testing and benches |
| [docs/PORTING.md](docs/PORTING.md) | how branches, rounds of work and the checks go |
| [docs/idiomatic.md](docs/idiomatic.md) | the state of the Rust code and what is left to improve |
| [PORT.md](PORT.md) | the port from C++: what was done |
| [PORT_LEARNINGS.md](PORT_LEARNINGS.md) | every problem met so far and its fix |
| [docs/RUST_PLAN.md](docs/RUST_PLAN.md), [docs/progress/](docs/progress/) | the move to Rust, area by area (history) |
| [docs/MODS.md](docs/MODS.md), [docs/CLASSIC_MOD.md](docs/CLASSIC_MOD.md) | mods, and the one that comes with the game |
| [docs/DATA_FORMATS.md](docs/DATA_FORMATS.md), [docs/MODEL_FORMATS.md](docs/MODEL_FORMATS.md) | the file formats |
| [docs/MODDING_PLAN.md](docs/MODDING_PLAN.md) | rules as data and lifted limits: what is done, what is left |
| [docs/TRANSLATIONS.md](docs/TRANSLATIONS.md) | the languages |
| [Computer players](docs/Ai/README.md) | AI research, strategy, Lua interfaces and benchmarks |
| [Classic AI campaign](docs/Ai/CLASSIC_AI_CAMPAIGN.md) | playtest notes, experiment results, rejected changes and replay instructions |
| [tools/harness/README.md](tools/harness/README.md) | the live-game test harness |

## License

No license is granted. Empire Earth is the property of its rights holders. The Rust crates the build fetches keep their
own licenses. Among them is Lua 5.5 (MIT; Lua.org, PUC-Rio), the script language of the computer players and the mods,
compiled from the `lua-src` crate's sources.

The "Age of AI" computer player (`data/ai/ageofai/`) is a Lua port of Grille's
[Empire Earth: Age of AI](https://github.com/Grille/Empire-Earth-Age-of-AI) (GPL-3.0, Copyright Grille and the Age
of AI contributors), ported with the author's permission. Those files are GPL-3.0 (`data/ai/ageofai/LICENSE`), and
`data/ai/ageofai/UPSTREAM` names the upstream commit they follow.
