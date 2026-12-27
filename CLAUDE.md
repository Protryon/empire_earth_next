# empire_earth_next

*Empire Earth: The Art of Conquest*, ported to Rust: a Cargo workspace (`crates/`) that builds one statically linked
x86_64 `EE-AOC.exe` (Windows), plus Linux and macOS builds. No C++ is left (`src/` holds only the Windows resources).
The game may diverge from the original. Long-term goals: Rust and deep, data-driven modding. There are no compatibility
goals with the retail data, saves or multiplayer.

Read first: `README.md` (what builds and how), `docs/DEVELOPING.md` (requirements, data, testing, benches),
`docs/idiomatic.md` (the state of the Rust code), `docs/PORTING.md` (how lanes, branches and checks work, and the
port's lessons), `PORT.md` (the port), `PORT_LEARNINGS.md` (every problem met and its fix; keep it current),
`docs/MODDING_PLAN.md` (rules as data, lifted caps, status), `docs/MODS.md` (mods), `docs/DATA_FORMATS.md`,
`docs/MODEL_FORMATS.md`, `docs/Ai/AI_RESEARCH.md`, `tools/harness/README.md`.

## Project structure

| Path | What |
|---|---|
| `crates/` | All the code: one Cargo workspace (below) |
| `data/db`, `data/lang`, `data/ai` | The db tables and rules documents, the translations, the computer players' Lua: in git, edited here. The rest of `data/` is fetched media, never committed |
| `mods/` | The mods that come with the game, each off by default: Empire Earth Classic, made by `tools/eedata/classic.py` (docs/CLASSIC_MOD.md) |
| `src/Empire Earth` | Only the Windows resource script, icon, cursor and bitmap |
| `tests/` | Data for checks: `iced_references` (frozen UI images), `ai_units`, `llm`. The Rust tests are in the crates |
| `tools/` | Python tools: builds, gates, `harness/` (live game tests), `eedata/` (db converter), `eemodel/`, `port/` (censuses and ratchets), `sim_*.py` (headless simulation checks) |
| `docs/` | Guides; `docs/progress/` has one file per lane or step, indexed in its `README.md`; `docs/lobby/openapi.yaml` is the lobby's contract |
| `deploy/lobby` | The lobby server's Docker and Caddy setup |
| `build/` | All output, untracked. `.dev/worktree/` holds agents' worktrees |

### Crates, lowest layer first

| Crate | What | Workspace dependencies |
|---|---|---|
| `ee_base` | Platform layer (window, files, time), threads, strings, codecs, input, the GE math, PNG and JPEG readers | none |
| `ee_lua` | The Lua 5.5 VM | none |
| `ee_game_platform` | Native services for the executables: faults, splash, stdio | none |
| `ee_data` | The db tables, their text compiler, the rules documents | base |
| `ee_mods` | Mods in OpenEE64's format: a mod's Lua over the db tables, and the changed tables as text (docs/MODS.md; `ee_game::mods` loads them) | base, data, lua, models |
| `ee_models` | Model records shared by simulation and renderer; the glTF decoder is its `gltf` feature | base |
| `ee_sim` | The simulation. Never render, audio, network or UI (`rust_build.py sim-deps` checks it) | base, data, models, lua |
| `ee_hud` | Shared command panels, unit marks, shortcuts and minimap data | base, data and sim with the `world` feature |
| `ee_render` | The wgpu renderer (`renderer/`), what a frame shows (`frame/`), the draws of the 3D scene (`scene/`), the effects (`effects/`), the search for model and texture files (`openformats/`) | base, data, hud, models, sim |
| `ee_audio` | Sound manager, mixer, music | base |
| `ee_iced` | The iced UI shell | base |
| `ee_lobby_api`, `ee_lobby_rooms` | Lobby protocol types and shared room rules | rooms uses api |
| `ee_lobby_client`, `ee_lobby_server`, `ee_lobby_edge` | Native client and its `ee-lobby-bot` binary, PostgreSQL server, Cloudflare Worker bindings | lobby api, plus rooms for both servers |
| `ee_net` | Network engine, TCP transport (`tcp`) and the in-process LAN lobby (`lobby::pocket`) | base, lobby api, client, rooms |
| `ee_match_api` | Match messages, media manifest and duel protocol | none |
| `ee_match` | Installed data catalog and the session shared by desktop crossplay and browser workers | data, models, sim, plus base, hud and match api for sessions |
| `ee_play` | Match controls, camera, world rendering and texture streaming | base, hud, match api |
| `ee_game` | The game, shared Iced views and the programs `ee-aoc` and `ee-sim` | game and client libraries for the selected target |
| `ee_web` | Browser presentation, downloads and input adapters | base, game, hud, iced, lobby api, match api, net, play |
| `ee_web_probe` | Isolated browser experiments for `tools/wasm/probe.py` | base, iced, play |
| `ee_fuzz` | Development only: fuzz targets for the parsers (docs/progress/fuzzing.md) | base, data, models, sim, net, game; lobby api |
| `xtask` | The capture digests of `tools/sim_capture.py` | none |

An old crate is a module named after it (`ee_units` is `ee_sim::units`; docs/progress/crate-restructure.md).

### Where things are

- `ee_sim`: `world` (the `World` and its stores), `units` (by far the largest: units, goals, groups, players), `combat`,
  `astar` (paths), `formations`, `tech` (tech tree, calamities), `scenario`, `rmap` (random maps), `terrain`, `geom`
  (hit tests), `ai` (the Lua host and its bindings), `cp` (the computer player's economy), `netmsg` (the game
  messages' wire format), `app`. Typed ids are in `ids.rs`, their storage in `arena.rs`.
- `ee_game`: `iced_ui` (every screen the player sees), with the state behind them in `menu`, `hud`, `editor`,
  `civilization`, `lobby`; `commands` (queued actions); `input`; `rts` (the physics and graphics loops); `gamecpp`
  (startup, saves, sessions, adapters to the simulation); `ui_runtime` (the UI thread, navigation); `ui_host` (older
  UI adapters); `sim_world.rs` (who may borrow the `World`, and when); `sim_driver` (EE-SIM); `fixture` (the live
  tests' driver, on only with `EE_TEST_UI`).
- The old `ee_game::screens` is gone; docs/progress/screens-modules.md says where each module went.

### Threads and state

- The main thread runs only winit's event loop. The game (UI, loading, sessions) runs on a worker thread, and the
  physics thread runs the simulation tick, including the computer players. Drawing, networking, music and
  loading have their own threads (docs/progress/winit-loop-audit.md).
- A game's simulation state belongs to its `World`, passed down as `&World` or `&mut World`. `ee_sim` has no mutable
  globals, and `tools/port/sim_globals.py` keeps it so. Outside it, go through `ee_game::sim_world`: a tick writes under
  its gate, the UI and the frame setup read under it. Don't open the world again inside a borrow.
- The simulation is lockstep: the same inputs must give the same bits on every machine. `crates/ee_sim/clippy.toml`
  bans what breaks that (unstable sorts, the platform's libm).
- New code uses typed ids and `Option`, not integers with 0 or -1 for "none". Many older functions still pass ids as
  `u64` or `usize`: see docs/idiomatic.md and docs/progress/typed-interfaces.md.
- Unsafe code is allowed only in `ee_base`, `ee_game_platform` and `ee_lua`. The other crates have
  none (nearly all forbid or deny it), and `tools/port/unsafe_census.py --ratchet <base>` must not rise.

## Building the game

```
python -I tools/build_game.py -j 10                 # -> build/game/EE-AOC.exe, EE-SIM.exe (+ .pdb)
python -I tools/build_game.py -j 10 --test-profile  # -> build/game-test/ (harness image)
python -I tools/build_game.py --bin ee-sim          # only the headless simulation (or --bin ee-aoc)
python -I tools/build_game.py --pgo                 # Windows: record a new profile, then build with it (about 30 min)
python -I tools/build_game.py --no-pgo              # without a profile (to compare the speed of two versions)
cargo check -p ee_game                              # compile only, link nothing
python -I tools/rust_build.py gate                  # language catalogs, sim-deps, tests, clippy, rustfmt
python -I tools/rust_build.py sim-deps              # only the check of ee_sim's dependencies (seconds)
python -I tools/sim_bench.py --name X --seeds 2-7 --jobs 2   # EE-SIM games: seeds x settings (DEVELOPING.md)
python -I setup.py                                  # first-time setup: tools, fonts, media, build
python -I update.py                                 # pull, refresh the fonts, rebuild, fetch changed media
```

- Requirements: LLVM, the VS 2022 Build Tools C++ workload (MSVC linker, UCRT, Windows SDK), Rust through rustup
  (`rust-toolchain.toml` pins the version), Python 3.12, 7-Zip and the GitHub CLI. The built-in fonts are embedded at
  build time: `python -I tools/fetch_posix.py fonts fonts-cjk` once per checkout (`setup.py` does it). The harness self
  test and the retired debugger harness also need MSYS2 `mingw-w64-x86_64-gcc` and pip `pefile capstone`.
- Cargo's output stays in the checkout's own `build/rust` (`.cargo/config.toml`). Never share a `CARGO_TARGET_DIR`
  between worktrees: one can link what another built (PORT_LEARNINGS.md "A shared CARGO_TARGET_DIR").
  `RUSTC_WRAPPER=sccache` (optional) shares compiles instead.
- Profile-guided builds (PGO, Windows; `tools/pgo.py`, docs/DEVELOPING.md "Profile-guided builds"): the simulator takes
  21-23% less processor time, and games play out the same.
  - Release and `--test-profile` builds use the last recording by default, if the simulation's code is still the one it
    was recorded from, and print which one; otherwise the build is plain and says so. The recording lies in the main
    checkout's `build/pgo`, shared by all worktrees. Their objects are in
    `build/pgo/use` and `build/pgo/use-test`, a plain build's in `build/rust` and `build/cargo-test`.
  - Never build with an old recording (`--pgo-profile`): rustc may not finish `ee_sim`, and the gain was gone after a
    day of large changes. Record (`--pgo`) when a fast simulator is worth half an hour, not for every change.
  - Measure a code change with `--no-pgo` on both versions; otherwise the newer one looks slower than it is.
  - `--pgo` changes the default of every worktree on the machine: don't run it during another session's measurement.
  - Only the Windows release package records and uses a profile (`release.yml`); Linux, macOS and `windows-exe` are plain.
- Linux/macOS: `python -I tools/fetch_posix.py fonts fonts-cjk`, then `python -I tools/xbuild.py game -j 8`.
  - `xbuild.py sim` builds the same and is for headless use (no app bundle); `--smoke` starts the result once.
  - `xbuild.py targets` lists the targets and marks this machine's.
  - `posix_game.py` drives the game (see docs/DEVELOPING.md).

## macOS (and Linux)

The owner also develops on an Apple Silicon Mac. There the Windows build, its harness (`tools/harness/game_session.py`,
a Win32 debugger) and `tools/gates.sh` cannot run; the POSIX tooling below stands in for them.

- Setup: `brew install python@3.12 rustup`, then `rustup-init -y`. The system `python3` is 3.9: run every tool with
  `/opt/homebrew/bin/python3.12 -I ...`. Then `fetch_posix.py fonts fonts-cjk` (above).
- Build: `python3.12 -I tools/xbuild.py game -j 12` -> `build/xbuild/macos-arm64/game/ee-aoc` and `Empire Earth AoC.app`
  (also copied to `build/game/`).
  - AddressSanitizer: run it first for any crash. It stops at the first bad access, which found most of the macOS bugs.
    `xbuild.py --sanitize` only prints that stable Rust has no sanitizers; build it with a nightly toolchain:
    `RUSTFLAGS=-Zsanitizer=address cargo +nightly build --release -p ee_game --bin ee-aoc --target aarch64-apple-darwin
    --target-dir build/cargo-address` -> `build/cargo-address/aarch64-apple-darwin/release/ee-aoc`.
  - Builds are incremental through Cargo. For a compile check while a game runs: `cargo check -p ee_game`.
    `EE_XBUILD_OUT=DIR` stages into another folder than `build/xbuild`.
- Data: `python3 -I tools/fetch_data.py` unpacks the latest media releases straight into the repository's `data/`
  (the game's `Data` folder, beside the committed `data/db`, `data/lang` and `data/ai`, which it never touches; it
  skips the parts already current; `--without textures-4x` leaves the 1.3 GB part out or removes it). Rerun it when a
  media release changes. It also makes `build/data-root`, the data root: `Data` there is a symlink to `data/`, beside
  `Users` and the `.cfg` files. Run with `EE_DATA_ROOT=$PWD/build/data-root build/xbuild/macos-arm64/game/ee-aoc`;
  `posix_game.py`, `play_posix.py` and `sim.py --data open` use it by default. (An old download, `data/Data`,
  `data/bundles.json` or `build/data`, is not used any more and can be deleted.)
- Live tests: `tools/harness/posix_game.py --exercise menu|random-game|ai-game`. Evidence goes to `build/posix_game/<time>/`:
  `game.log`, `summary.json`, `samples.json`, window captures. Useful options:
  - `--exe` (e.g. the ASan build), `--play-seconds`, `--max-game-seconds`;
  - `--capture-every`, `--zoom-captures 100 200`, `--lobby-check 215=1` (Reveal Map), `--ai-players`.
  - It drives the game's own UI fixture (`crates/ee_game/src/fixture/`, on only with `EE_TEST_UI`):
    the presentation bridge's `ui-state.txt` / `test.command` formats plus telemetry and a `zoom` command. The
    fixture directory must be absolute (the game changes into its data root).
  - Captures: `macos_window.swift` + `screencapture -l` (the terminal needs Screen Recording permission). One
    game at a time: captures find the window by process name.
  - A game started from a background shell is never made the active application, so macOS keeps it out of full
    screen: harness runs are windowed. Full screen can only be checked by a manual launch.
  - Before pushing from the Mac: a full build, the AddressSanitizer build (above), and an ASan `ai-game` run
    (`posix_game.py --exe`) with no `ERROR: AddressSanitizer` in `game.log`. Say that the Windows gates did not run.
- Playtesting: `python3.12 -I tools/play_posix.py --fast [--build]` plays the plain build under lldb; `--exe EXE`
  another one, such as the ASan build (without either it looks for the old `game-address/` build and stops).
  Each session goes to `build/playtest/<time>/`: `game.log`, and after a crash `crash.txt` (every thread's
  backtrace, the registers), a stack-only `core` and any `asan.*` report.
- Diagnostics:
  - `EE_RENDER_STATS=<n>`: the renderer's stats line every n frames; its forerunner found the vertex-stride bug from
    "clip x 3e20".
  - `EE_GX_RENDER_SCALE=1`: no render scale. `EE_WINDOW_EVENT_LOG=1`: window events.
  - `EE_CONFIG=<file>`: a scratch `config.yaml`. `lldb --batch -o run -k "bt"` for crashes.
  - lldb regex breakpoints are too slow on this binary; a temporary `eprintln!` is faster (remove it before
    committing).
- Bug patterns found here, most from the C++ (PORT_LEARNINGS.md "The POSIX game with real data", "macOS: sound, full screen..."):
  - LP64 leftovers: `long` in GPU structs, pixel pointers, float bits, 0x80000000 sentinels, 32-bit sums;
  - Windows CRT behaviour: CR LF text mode (now `ee_base::plat_sys::text_mode`) and `C:\` paths (now `native_path` in
    `ee_base::plat_core::path`);
  - arm64 float->int saturation;
  - UB that the 32-bit original survived.

## Building the data

The game reads one loose `Data` folder next to the exe:
- db tables as text (CSV/YAML, with an `id` on every row; the game never reads a `.dat` table);
- the rules documents in `Data/db`: `combat.yaml`, `gameoptions.yaml`, `civbuilder.yaml`, `civpowers.yaml`,
  `aipersonalities.yaml`, `epochs.yaml`;
- the computer players' Lua scripts and their manifest `ais.json` in `Data/ai`;
- the translations in `Data/lang` (docs/TRANSLATIONS.md);
- models as glTF, textures and the other pictures (pointers, palettes, volcano) as PNG.

These open forms are all the game reads (docs/RUST_PLAN.md D9): no `.dat` db file, `.cem` model or `.sst`/`.tga`
texture, and no fallback to one; a missing text table stops the game with its name. The media converters below still
read the binary forms of the two retail installs; nothing reads the retail db tables any more.

`Data/db`, `Data/lang` and `Data/ai` are in git: the repository's `data/db` is the game's `Data/db` (text only),
`data/lang` is `Data/lang` and `data/ai` is `Data/ai`. They are the source: edit them there. The rest of `Data` (the media) is built from
the retail installs or fetched from the releases.

There is no `data.ssa` and no registry. Settings live in `config.yaml` next to the exe (`EE_CONFIG` overrides it).

```
python -I tools/open_data.py build build/open_data/tree [--force]  # from the two installs (read only), ~4 min
python -I tools/open_data.py sync build/open_data/tree             # Data/db, Data/lang, Data/ai from data/ (seconds)
python -I tools/open_data.py pack build/ee_open_media-<sha>.zip --part media   # release part: all but db, lang, ai
python -I tools/fetch_data.py [--without textures-4x]            # the media releases into data/ (+ build/data-root)
python -I tools/open_data.py check build/open_data/tree        # also: no binary form in the tree
python -I tools/make_play_dir.py C:\EE-play [--data TREE|ZIP|DIR ...]   # exe + data
```

The table tool is `tools/eedata/eedata.py`. Run `-h` for the full list.
- `check`: **the data gate**, over `data/db` itself (seconds; needs no retail install):
  - every table and rules document is there, and nothing else;
  - every table compiles (known fields, values in range, references that name a row) and every rules document validates;
  - record sizes;
  - no name that mods may use is gone or has another number (`tools/eedata/mod_names.txt`; `eedata.py modnames`
    freezes new ones);
  - `specs.json` and the generated Rust current.
- `cppgate`: the game's text compiler (`crates/ee_data`, its `ee_data_gate` program) against the Python one
  (`tables.py`): every table and 146 edited texts byte for byte, the whole tree through the game's loader, and which
  edited rules documents it accepts (`tools/eedata/cppgate/golden.json`).
- `specs` / `cppgen` / `rustgen` / `rulesgen`: regenerate `specs.json` and the generated Rust in `crates/ee_data/src`:
  `world_constants.rs`, `generated/specs_gen.rs` and `generated/rules_gen.rs` (`--check` only compares).
- `extra TEXTDIR OUT [--units N --effects --epoch --front-epoch --options --civ --rules-demo]`: test content past the old caps.
- `doc epochs TEXTDIR`: a readable epochs table.

The game's defaults for a key a rules document leaves out come from `tools/eedata/rules_schema.json`
(`crates/ee_data/src/generated/rules_gen.rs`, read by `rules.rs`). After changing the schema, run `rulesgen`, `check`
and `cppgate`.

`open_data.json` in a tree records a hash of the converter code and of `data/db`, `data/lang` and `data/ai`. The
harness rebuilds a tree whose converter code changed, and refreshes `Data/db`, `Data/lang` and `Data/ai` in place when
their sources changed (`open_data.py sync`); `tools/sim.py` copies the checkout's `data/db`, `data/lang` and `data/ai`
into every stage. No run plays a stale tree.

## Gates

Before merging or pushing any code change, all of these are required:

1. `python -I tools/build_game.py -j 10` and `python -I tools/build_game.py -j 10 --test-profile` both build and link
   without errors.
2. `python -I tools/eedata/eedata.py check` prints PASS. If tables, rules or the text compiler changed, `cppgate`
   must pass as well.
3. `bash tools/gates.sh` (test profile; logs in `build/gates/`). It runs the fixture driver
   (`tools/harness/fixture_game.py`: the game's own UI fixture, telemetry and game log, the harness clock through
   PlatSim; no record layout, mangled name or import hook) on the data in `build/data-root` (what `fetch_data.py`
   makes; else `build/open_data/tree`, else the main checkout's `build/data-root`; `EE_GATES_TREE` names another). The
   script ends `GATES PASS` when all of these pass:
   - a tour: main menu, settings tabs, a random map, 120 s of play, the rendering checks and the F3 input check.
     Pass: `RESULT PASS tour`;
   - controls: units selected with a box, orders, a house built by hot key and a barracks by click, scrolling. Pass:
     `RESULT PASS random-game`;
   - the screens of a single player game, in three parts. Pass: `RESULT PASS screens menus`, `save` and `second`;
   - the scenario editor and the campaign editor. Pass: `RESULT PASS editor`;
   - a seeded 2-AI Hard Small game to the time cap (`--time-factor 32 --pt-rate 40`). Pass:
     `RESULT PASS ai-game outcome time-cap` with both AI players alive (`alive_computers [2, 3]`; units
     e.g. `[4, 43, 43]`, player 1 being the idle human) and both running the lobby's Classic, classic_lua
     (`engines ['classic_lua', 'classic_lua']`, `--engine-check`). Unit counts vary a little between runs.
   - a LAN game between two instances through the LAN page on the lobby protocol (`tools/harness/lan_game.py`: the
     host's pocket lobby, the joiner finds it by discovery and joins, both play 60 s over the LAN sockets). Pass:
     `RESULT PASS lan-game`.
   - The PT at the cap is the driver's poll (once a real second, about 1,300 PTs at 32 x), not the game: compare it
     only against the same build's spread. GX errors are in `summary.json` (`gx_errors`).
   - `bash tools/gates.sh --legacy` (the debugger harness, `game_session.py`) is retired from the gates (2026-12-03):
     it is not required for a push or a `main` merge. Its guards (registry writes, files outside the stage,
     non-loopback sockets) are still to move into the fixture driver; until then the code stays, unused. It cannot
     run today: it needs the C++ build's image, link map and record layouts (`build/clang-test`).

- Harness self test, no game, about 1 minute: `python -I tools/harness/selftest/selftest.py`. Run it after any
  change under `tools/harness/`. (Its last part, the state probe, needs the C++ record layouts: the run stops there with
  `KeyError: 'no layout for class EEPhysics'`; the cases before it must all print `PASS`.) It needs Windows. The part
  that runs everywhere, in seconds: `python3 -m unittest discover -s tools/harness/selftest`.
- Harness slots: up to 3 live sessions run at once (`EE_HARNESS_SLOTS`), each in its own slot (its own mutex name,
  TCP and WON lobby ports, stage and evidence: tools/harness/README.md "Harness slots"). Run every harness session
  through `python -I tools/harness/slot.py run --owner <branch> -- <the session's command>`: it waits for a free slot
  (`<main checkout>/build/harness.slot.K`, shared by all worktrees), runs the command with `EE_HARNESS_SLOT=K` and
  releases the slot. `gates.sh` takes one itself; `slot.py status` lists the holders.
- `--no-render` AI games skip most 3D draws, so their windows look garbled by design. Judge display only from the
  tours.

## Data and release rules

- Never commit retail game data or bulk derivatives of it. The only exceptions, each the owner's decision:
  - `data/db`: the db tables converted to text and the rules documents (2026-11-15). It holds only `.csv` and `.yaml`
    (`check` fails otherwise);
  - `data/ai`: our own scripts;
  - `data/lang`: the translations, the game's strings and the lobby's texts (2026-11-30);
  - `mods/Empire Earth Classic`: the mod that gives the game the original's content, made from its tables
    (2026-12-23). What `classic.py compare` writes stays out;
  - `tests/iced_references`: the frozen reference images of the UI for the iced parity gate (2026-12-10).
- Everything else stays out, in `data/` or anywhere else: media (models, textures, sounds, music, fonts, the 4x
  textures), retail binaries (`.dat`, `.ssa`, `.cem`, ...), logs and campaigns. The `.gitignore` covers `build/`,
  `toolchain/` and everything under `data/` but `data/db`, `data/lang` and `data/ai`.
- Media bundles go only to **GitHub Releases** of this repository (no git, no LFS). Create them with
  `gh release create ... -R Protryon/empire_earth_next --target main` (always `-R`: with the upstream remote present,
  gh may pick the wrong repository).
- The media ship in two releases, a home-made git LFS: `tools/fetch_data.py` unpacks them into `data/` and records
  each part's tag and files in `data/.fetched.json`, so a newer release replaces only its own files:
  - `open-media-<sha>`: `ee_open_media-<sha>.zip` (`pack --part media`: models, original textures, sounds, fonts);
  - `open-textures-4x-<sha>`: `ee_textures_4x-<sha>.zip` (`Data/Textures-4x`, tools/upscale).
- There is no db release: the tables, rules documents and scripts are commits to `data/db` and `data/ai`, and the
  `v*` release packages (`.github/workflows/release.yml`) carry them as `Data/db` and `Data/ai` (and `data/lang` as
  `Data/lang`). Republish the media part only when the models, textures or other converters change; the 4x part when
  tools/upscale's output changes.
- The original game's campaigns stay out of the bundle.

## Git

- Port work happens on `rust`, the staging branch; `main` only takes a `rust` tip after the full check (gates
  included) passes on it, and is then merged back into `rust` (docs/PORTING.md, "Branches and the flow of work").
- For parallel agents, create worktrees by hand (`git worktree add -b <name> ../empire_earth_next-<name> origin/rust`;
  `main` for work that targets main directly), merge them back with `--no-ff`, then remove them.
- Merge, never rebase: both for upstream (see PORT.md "Upstream sync") and for `origin/main` when a push is
  rejected. The owner also pushes from other machines (e.g. macOS), so fetch before pushing.
- Never push to the `upstream` remote (its push URL is disabled on purpose). Nothing about this repository goes to
  the upstream project: no branches, releases, README mentions or issues.
- One concern per commit. Commit messages end with the co-author line from the session.
- Secrets (API keys) are never written into the repository.
