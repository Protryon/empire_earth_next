# empire_earth_next

*Empire Earth: The Art of Conquest*, ported to Rust: a Cargo workspace (`crates/`) that builds one statically linked
x86_64 `EE-AOC.exe` (Windows), plus Linux and macOS builds. No C++ is left (`src/` holds only the Windows resources).
The game may diverge from the original. Long-term goals: Rust and deep, data-driven modding. There are no compatibility
goals with the retail data, saves or multiplayer.

Read first: `README.md` (what builds and how), `docs/DEVELOPING.md` (requirements, data, testing, benches),
`docs/idiomatic.md` (the state of the Rust code), `docs/PORTING.md` (how lanes, branches and checks work, and the
port's lessons), `PORT.md` (the port), `PORT_LEARNINGS.md` (every problem met and its fix; keep it current),
`docs/MODDING_PLAN.md` (rules as data, lifted caps, status), `docs/DATA_FORMATS.md`, `docs/MODEL_FORMATS.md`,
`docs/AI_RESEARCH.md`, `tools/harness/README.md`.

## Building the game

```
python -I tools/build_game.py -j 10                 # -> build/game/EE-AOC.exe, EE-SIM.exe (+ .pdb)
python -I tools/build_game.py -j 10 --test-profile  # -> build/game-test/ (harness image; objects in build/cargo-test)
python -I tools/build_game.py --bin ee-sim          # only the headless simulation (or --bin ee-aoc)
cargo check -p ee_game                              # compile only, link nothing
python -I tools/rust_build.py gate                  # language catalogs, sim-deps, tests, clippy, rustfmt
python -I tools/rust_build.py sim-deps              # only the check of ee_sim's dependencies (seconds)
python -I tools/sim_bench.py --name X --seeds 2-7 --jobs 2   # EE-SIM games: seeds x settings (DEVELOPING.md)
python -I setup.py                                  # first-time setup: tools, fonts, media, build
python -I update.py                                 # pull, refresh the fonts, rebuild, fetch changed media
```

- The crates (`crates/`):
  - base and data: `ee_base` (platform, leaves, files, input, the GE math, the PNG and JPEG readers), `ee_data` (the
    db tables, the text compiler, the rules documents), `ee_models` (model records shared by the simulation and the
    renderer; the glTF decoder is its `gltf` feature), `ee_lua` (the Lua 5.5 VM);
  - `ee_sim`, the simulation: never render, audio, network or UI. Its only workspace dependencies are `ee_base`,
    `ee_data`, `ee_models` and `ee_lua` (`rust_build.py sim-deps` checks it);
  - `ee_render`, `ee_audio`, `ee_net`, `ee_net_tcp` (the TCP plug-in), `ee_iced` (the iced UI shell);
  - the lobby protocol: `ee_lobby_api`, `ee_lobby_client`, `ee_lobby_pocket` (the LAN host's), `ee_lobby_rooms`,
    `ee_lobby_server`, `ee_lobby_bot` (a headless lobby player for the gates). The WON stack is gone: the game's lobby
    shell is `ee_game::lobby`;
  - `ee_game_platform` (native services for the executables: faults, splash, stdio) and `ee_game`, the game itself,
    with the two programs `ee-aoc` and `ee-sim`;
  - `xtask`: the capture digests of `tools/sim_capture.py`.
- An old crate is a module named after it (`ee_units` is `ee_sim::units`; docs/progress/crate-restructure.md).
- Requirements: LLVM, the VS 2022 Build Tools C++ workload (MSVC linker, UCRT, Windows SDK), Rust through rustup
  (`rust-toolchain.toml` pins the version), Python 3.12, 7-Zip and the GitHub CLI. The built-in fonts are embedded at
  build time: `python -I tools/fetch_posix.py fonts fonts-cjk` once per checkout (`setup.py` does it). The harness self
  test and the retired debugger harness also need MSYS2 `mingw-w64-x86_64-gcc` and pip `pefile capstone`.
- Cargo's output stays in the checkout's own `build/rust` (`.cargo/config.toml`). Never share a `CARGO_TARGET_DIR`
  between worktrees: one can link what another built (PORT_LEARNINGS.md "A shared CARGO_TARGET_DIR").
  `RUSTC_WRAPPER=sccache` (optional) shares compiles instead.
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
  - `EE_GX_STATS=<n>`: draw summaries; it found the vertex-stride bug from "clip x 3e20".
  - `EE_GX_RENDER_SCALE=1`: no render scale. `EE_WINDOW_EVENT_LOG=1`: window events.
  - `EE_CONFIG=<file>`: a scratch `config.yaml`. `lldb --batch -o run -k "bt"` for crashes.
  - lldb regex breakpoints are too slow on this binary; a temporary `eprintln!` is faster (remove it before
    committing).
- Bug patterns found here, most from the C++ (PORT_LEARNINGS.md "The POSIX game with real data", "macOS: sound, full screen..."):
  - LP64 leftovers: `long` in GPU structs, pixel pointers, float bits, 0x80000000 sentinels, 32-bit sums;
  - Windows CRT behaviour: CR LF text mode and `C:\` paths, now both in `PlatFOpen`;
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
texture, and no fallback to one; a missing text table stops the game with its name. The converters below still read
the binary forms of the two retail installs: that is where the open tree comes from.

`Data/db`, `Data/lang` and `Data/ai` are in git: the repository's `data/db` is the game's `Data/db` (text only),
`data/lang` is `Data/lang` and `data/ai` is `Data/ai`. Edit them there. The rest of `Data` (the media) is built from
the retail installs or fetched from the releases.

There is no `data.ssa` and no registry. Settings live in `config.yaml` next to the exe (`EE_CONFIG` overrides it).

```
python -I tools/open_data.py build build/open_data/tree [--force]  # from the two installs (read only), ~4 min
python -I tools/open_data.py sync build/open_data/tree             # Data/db, Data/lang, Data/ai from data/ (seconds)
python -I tools/open_data.py db-regen                              # data/db converted again from retail
python -I tools/open_data.py pack build/ee_open_media-<sha>.zip --part media   # release part: all but db, lang, ai
python -I tools/fetch_data.py [--without textures-4x]            # the media releases into data/ (+ build/data-root)
python -I tools/open_data.py check build/open_data/tree        # also: no binary form in the tree
python -I tools/make_play_dir.py C:\EE-play [--data TREE|ZIP|DIR ...]   # exe + data
```

The db converter is `tools/eedata/eedata.py`. Run `-h` for the full list.
- `check`: **the data gate**:
  - a text -> db -> text round trip of every table;
  - every value the game reads equals retail;
  - record sizes;
  - `specs.json` and the generated Rust current;
  - the committed `data/db` equals a fresh conversion of retail, file for file (every difference is listed).
- `cppgate`: the game's text compiler (`crates/ee_data`, its `ee_data_gate` program) over every table, against the
  Python importer and the digests recorded from the C++ compiler, plus content-dump parity.
- `specs` / `cppgen` / `rustgen` / `rulesgen`: regenerate `specs.json` and the generated Rust in `crates/ee_data/src`:
  `world_constants.rs`, `generated/specs_gen.rs` and `generated/rules_gen.rs` (`--check` only compares).
- `extra TEXTDIR OUT [--units N --effects --epoch --options --civ --rules-demo]`: test content past the old caps.
- `export` / `import` / `install`: binary <-> text conversion (`open_data.py db-regen` writes `data/db`).
- `doc epochs TEXTDIR`: a readable epochs table.

The rules documents are written by `tools/eedata/rules.py` from the same schema (`tools/eedata/rules_schema.json`) as
the game's defaults (`crates/ee_data/src/generated/rules_gen.rs`, read by `rules.rs`). After changing a rule default on
either side, rerun `check` and `cppgate`.

After a converter or format change: `open_data.py db-regen`, then commit `data/db` with the change (`check` fails
until they agree).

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
   PlatSim; no record layout, mangled name or import hook) on the open tree (`EE_GATES_TREE` names it, default
   `build/open_data/tree`; there is no binary tree any more). The script ends `GATES PASS` when all of these pass:
   - a tour: main menu, settings tabs, a random map, 120 s of play, the rendering checks and the F3 input check.
     Pass: `RESULT PASS tour`;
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
  `KeyError: 'no layout for class EEPhysics'`; the cases before it must all print `PASS`.)
- Harness slots: up to 3 live sessions run at once (`EE_HARNESS_SLOTS`), each in its own slot (its own mutex name,
  TCP and WON lobby ports, stage and evidence: tools/harness/README.md "Harness slots"). Run every harness session
  through `python -I tools/harness/slot.py run --owner <branch> -- <the session's command>`: it waits for a free slot
  (`<main checkout>/build/harness.slot.K`, shared by all worktrees), runs the command with `EE_HARNESS_SLOT=K` and
  releases the slot. `gates.sh` takes one itself; `slot.py status` lists the holders.
- `--no-render` AI games skip most 3D draws, so their windows look garbled by design. Judge display only from the
  tours.

## Data and release rules

- Never commit retail game data or bulk derivatives of it, with one exception: `data/db`, the db tables converted
  to text and the rules documents (the owner's decision, 2026-11-15), and `data/ai` (our scripts). Never media
  (models, textures, sounds, music, fonts, the 4x textures), retail binaries (`.dat`, `.ssa`, `.cem`, ...), logs or
  campaigns, in `data/` or anywhere else. `data/db` holds only `.csv` and `.yaml` (`check` fails otherwise). The
  `.gitignore` covers `build/`, `toolchain/` and everything under `data/` but `data/db`, `data/lang` and `data/ai`.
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
