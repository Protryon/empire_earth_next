# tools/harness: the live-game test harness

**The gates' path: the fixture driver** (`fixture_game.py`, `fixture_driver.py`; docs/RUST_PLAN.md R5a.7). It runs
the test-profile exe directly, with the game's own UI fixture (`src/Empire Earth/Empire Earth/EETestFixture.cpp`,
on when `EE_TEST_UI` names a directory) and nothing else: no debugger, no record layout, no mangled name, no import
hook. What it reads:

| Fact | Source |
|---|---|
| form stack, controls, combos, check boxes, command acknowledgement | `ui-state.txt` (`form`, `stack`, `control`, `combo`, `check`, `command`) |
| a command's verdict (`triggered`, `selected`, `rejected`) | the game's stderr (`TEST UI <verdict> ... (seq N, ...)`) |
| game time, PTs, game over, world players, map, local player | `game ms <t> ticks <PT> over <0/1> players <n> map <0/1> local <i>` |
| CTs, pause | `comm ct <n> last <n> paused <0/1> multiplayer <0/1>` |
| per player: observer, result, units (`mPopulationCount`), victory units, civilization flags, stock | `player <i> observer .. result .. population .. victory .. civ <locked> <chosen> stock f/w/s/g/i` |
| the harness clock's factor, frames written | `clock <num>/<den> ms <t> frames <n>` |
| frames (rendering checks) | Windows: the game window captured with `PrintWindow` (`PW_RENDERFULLCONTENT`); a game capture must differ from the one before it (a renderer that stopped presenting leaves the last picture). Elsewhere: `frame.request` -> `frame.bmp`, the next presented frame (GX's `GXTestSetPresentHook`/`GXTestReadFrame`, whose read-back times out on WARP) |
| GX errors | stderr `debugstring GX: wgpu error ...` (the game's debug output, `PlatDebugSetHandler`), counted in `summary.json` `gx_errors` |
| computer players, samples, the end | the game log `Logs/game-*.log` (EE-GAME lines), copied into the evidence |
| the switches taken | stderr `TEST UI clock factor N/D`, `TEST UI seed S` |
| input check | F3 posted to the game window (`WM_KEYDOWN/UP`), the pause read from `comm ... paused` |

The switches are environment variables the fixture takes only with `EE_TEST_UI` (`EETestFixtureConfigure`, first
in `EERun`): `EE_TEST_TIME_FACTOR` (the harness clock: `PlatSimSetTimeFactor`, `platform/PlatSim.h`; the platform
layer's clocks run F x real time and its sleeps, timers and wait timeouts 1/F, replacing the time shim),
`EE_TEST_SEED` (`gPlatSimSeed`, as `--seed`), `EE_TEST_NO_HUMAN_DEFEAT`, `EE_TEST_INSTANCE` (the single-instance
mutex's name) and `EE_TEST_PORT_OFFSET` (the harness slot's ports, below); `--no-render` is GX's `EE_GX_NULL3D`.

```
python -I tools/harness/fixture_game.py --exercise tour --input-check --play-seconds 120 [--data TREE]
python -I tools/harness/fixture_game.py --exercise ai-game --ai-players 2 --map-size Small --difficulty Hard        --max-game-seconds 600 --time-factor 32 --no-render --seed 2 --pt-rate 40 [--data TREE]
python -I tools/harness/fixture_game.py --exercise iced [--data TREE]
python -I tools/harness/fixture_game.py --exercise screens --part menus|save|second [--data TREE]
python -I tools/iced_compare.py --exercise iced --reference [--data TREE]
```

**Iced UI parity gate (`--exercise iced`, `tools/iced_compare.py`)**: `--exercise iced` tours the offline iced
screens (main menu, settings tabs, game tools, civ builder + save dialog, scenario editor + map/players/triggers/terrain
tabs, campaign editor, single player, campaign picker, custom campaign, load game, scenario picker, random map setup,
HUD at PT 30 and selected units at PT 1000, plus pause menu, chat input, diplomacy,
chat log, and save game over the halted 3D world). The fixture drives the screens by widget key with `iclick`
and `itype`, then records `stack`, `pt` and `selection` per milestone in `summary.json`. The reference gate runs
each exercise with normal and blank glyphs against `tests/iced_references`. It verifies gameplay state and
pixel differences at the frozen limits and writes Markdown, JSON and side-by-side PNG reports. Use
`--a DIR --b DIR` to compare two archived runs. Run `python3 -I tools/iced_compare_tests.py` for the comparison tests.

**The way through the screens (`--exercise screens`)**: run its three parts after a change to the screens or to the
navigation between them. Each starts its own random map and takes less than five minutes. `menus` covers the pause menu,
the settings and the chat log; `save` a save, its overwriting, a load and the list in the menus; `second` Exit game, a
second game and Resign. After Resign the game stays on the screen, halted, until the player leaves it with Exit game.
Not covered: multiplayer, and a player's own way to the chat log (a single player game has no button for it).

The stage is `build/fixture_game/stage` (the exe, the tree as hard links, a fresh `config.yaml` with the pins), the
evidence `build/fixture_game/<time>/` (`summary.json`, `game.log`, `ui/`, the frames, `rendering.json`,
`samples.json`, the game log). The last line is `RESULT PASS|FAIL <exercise> ...`. Not covered compared with the
debugger path: the guards (registry writes, files outside the stage, non-loopback sockets), the crash/abort hooks
(a crash ends the process and fails the run; a message box fails it), the RNG trace, `--instance`, the human driver
and the differential tools. `posix_game.py` is the same core with macOS captures. `tools/gates.sh --legacy` still
runs the debugger path below, but it is no longer a gate (retired 2026-12-03); its guards are to move into the
fixture driver before the code goes.

**Does the picture follow the mouse? (`mouse_stalls.py`, Linux with an X server)** It moves the display's own mouse in
the menu, in a game, with units chosen and with a building's ghost, and times the first picture that shows each motion.
A picture later than 0.3 s is a stall; more than `--max-bursts` bursts of them fail the run. Each stall is recorded with
what the main and the UI thread did meanwhile, and `--stacks N` writes every thread's stack during the first N. Run it on a
quiet machine, and compare two builds in turns. The file's head says what misled earlier versions.

### Harness slots: several sessions at once

Up to N live sessions (default 3: `EE_HARNESS_SLOTS`) run on this machine at once, each in its own **slot**, shared by
every worktree: the lock directories `<main checkout>/build/harness.slot.K` (`slot.py`). Take one for every session
(a fixture run, a LAN game, `gates.sh`, a legacy `game_session.py`) with

```
python -I tools/harness/slot.py run --owner <branch> -- python -I tools/harness/fixture_game.py --exercise tour ... --data TREE
python -I tools/harness/slot.py status
```

`run` waits for the first free slot, runs the command with `EE_HARNESS_SLOT=K` (in a job object: the game dies with
it), releases the slot and returns the command's exit code. A slot whose holder process is gone (owner.json: pid and
its start time) is stale and taken over; while the old single lock `build/harness.lock` exists it counts as one slot
held. `tools/gates.sh` takes a slot itself when `EE_HARNESS_SLOT` is unset. What a session in slot K keeps apart
(`--slot K` on the drivers overrides the variable; unslotted runs keep the old names and ports, so only one of those
at a time):

| Shared resource | Slot K |
|---|---|
| the single-instance mutex `MadDocSoftwarePresentsEmpireEarthExpansion` | `EE_TEST_INSTANCE=s<K>` (`lan_game.py`: `s<K>-host`, `s<K>-joiner`) |
| the game's port 33334 (bound by the local server in single player too) | + 16 (K + 1) (`EE_TEST_PORT_OFFSET` -> `gPlatSimPortOffset`) |
| the LAN discovery port 8585 (bound with address reuse: every game on it sees every LAN game) and the host's pocket lobby port 8888 | + 16 (K + 1) (`lan_port`; WON's `LobbyTestPortOffset`), so a slot's LAN list shows only its own games; the default game name is `lantest<K>` |
| the stage (exe, data links, `config.yaml`, `Logs/`) | `build/fixture_game/stage-s<K>` |
| the evidence directories (named by the start second) | `build/fixture_game/<time>-s<K>`, `build/lan_game/<time>-s<K>` |
| legacy `game_session.py` | `--instance K+1` (its stage `windowed_f_<K+1>`, the debugger's mutex bypass and port offset, the same 16 (K + 1)) |

Not shared: window lookups and captures go by the game's process id, input is posted to its window or sent through
its fixture, and the fixture directory is the run's own. A LAN game's two ends share one slot (one stage, one port
offset: the joiner reaches the host's game port by its own offset). The timing checks (F3 pause, scrolling, the
orders) wait on the game's telemetry, but a loaded machine still slows them: keep N at 3.

The rest of this file is the debugger harness (`game_session.py`), which depends on the build's record layout and
mangled names.

A port of the `empire_earth` reconstruction's `tools/boot` (the headless live-game harness: staging, the debugger
harness `exe_boot.c`, exercises, telemetry, AI games, the human driver and per-PT differential tooling) for this
repository's builds. The reconstruction's version runs the original game or a VC6 full link next to the retail DLLs,
reads memory at VC6 offsets, and binary-patches the images for the VM. Here:

- **The build under test** (`hbuild.py`): a test-profile build of the one static exe
  (`python -I build.py --test-profile windowed-software` -> `build/clang-test/exe/EE-AOC.exe`). The windowed and
  software-display policy (for the T&L renderer: the RGB software device) is compiled in, `WinMain` loads the
  presentation bridge, and the functions the harness hooks are kept out of line. The game's own mixer runs (on
  the mixer's null device when the machine has no audio output).
- **Offsets by member name** (`layout_gen.py`, `layout.py`): the build's record layouts (clang's dumps;
  `build.py` writes `<build>/layout.json`). `layout.off(cls, vc6_offset)` translates any of the reconstruction
  harness's VC6 offsets through the frozen VC6 layout `vc6_layout.json.gz`.
- **One image**: the engine, the renderer and the runtime are inside the exe, so every hook is an exe address from
  its map. The presentation bridge (`TestPresentation.dll`) gets the build's offsets, `ShowScene`'s RVA and the
  engine members it calls (`bridge_syms.h`, written at build time). `exe_boot.c --static-exe` arms the engine's
  `ESRecordNativeError`, the static runtime's `abort`, the RNG trace and the renderer checkpoints in the exe. The
  time shim renames the exe's WINMM import; the RDP mode proxy renames the exe's DDRAW import.

```
python -I build.py --test-profile windowed-software
python -I tools/harness/game_session.py --exercise tour [--play-seconds 120] --timeout 480000
python -I tools/harness/game_session.py --exercise ai-game --ai-players 2 --map-size Small --difficulty Hard \
       --max-game-seconds 600 --time-factor 32 --no-render --seed 2 --pt-rate 40 --timeout 2400000
```

The tour and random-game exercises check the rendering of the gameplay frame and (from `--play-seconds 10`) of
the play frame: the game view must be lit and varied, the mini map must show terrain
(`session_exercise.check_rendering`, thresholds in PORT_LEARNINGS.md "x87 range"; evidence `rendering.json`).
`EE_RENDER_STATS=<n>` in the environment makes the renderer log its draws every n frames (in the session log).

**The human command log** (TEST ONLY; the game log, on in every normal game, config.yaml debug "Game Log"): one
`EE-GAME <ms> p<n> order verb=<verb> units=<n> classes=<class>:<n>,... ids=<id>,... [target=<id>:<class>:p<owner>
@<x>,<y>] [at=<x>,<y>] [class=|tech=<name>] [queued=1] [forced=1]` line per human order as it executes in the
lockstep (EEPhysics::DrainInput: the same in multiplayer and replays), and `EE-GAME <ms> p<n> select units=...` when a
human's selection changes. The verbs and fields are in `include/ee/EEGameLog.h`. It only reads; the sim (no game
log) is unchanged by it. Off in the headless simulation.

**AI decision trace and benchmark** (docs/Ai/AI_RESEARCH.md stage 0). `EE_AI_TRACE=1` in the environment makes the
game write one `EE-AI` debug string per computer-player decision (`ee/EECPTrace.h`); `EE_AI_CHEATS` keeps only the
named AI cheats (`none` turns every one off; sets separated by `/` go to the players in turn from player 1, the idle
human, so `none/all` makes p2 cheat and p3 honest; TEST ONLY). `EE_AI_DEMAND` (`0`, `1`, or per player
as `0/1`) overrides the personalities' `economy.demand_split` (TEST ONLY). `EE_AI_EXP` names experiments per player the same way (`EECPExperiment`;
`ai_scorecard.py --key exp`; `nomilitia`, `nomtower`, `noprearmy`, `nofish`, `nofoodeco`, `nogoldfix`, `nonavalflee`, `noprepeace` and `nostone` turn off the personalities' `military.militia`, `military.militia_towers`, `military.prehistoric_army`, `economy.coast_fishing`, `economy.forage_patches`, `economy.claim_needed`, `military.naval_flee`, the Prehistoric peace and `epoch_pressure.stone_span`; `oldpatches` keeps forage_patches without the §8.28 claim range,
patch settlements and site towers, `nosettle` and `noguard` turn off one of those; the experiments `droprule`,
`span20`/`span25`/`span30`, `boatrush` and `threatspend` are §8.28's). `ai_trace.py extract|compare|summary` reads them from a
session log; `compare` is the determinism check (two runs of one seed must print the same lines).
`ai_bench.py` runs a matrix of seeded headless AI games with the trace on and writes `build/boot/ai_bench/<name>/`
(`results.json`, `results.csv`, the session logs; `--repeat 2` also compares the traces). `--jobs N` runs N games
at once as `game_session.py --instance 1..N` (own stage, config.yaml and ports each): 8 15-minute games take ~3.5 min
with 4 jobs instead of ~13, and same-seed pairs still match:

```
python -I tools/harness/ai_bench.py --name stage0 --seeds 2,3 --cheats all,none --repeat 2 --jobs 4
```

Requirements: the two game installs (Art of Conquest and the original Empire Earth; only read), MSYS2
`mingw-w64-x86_64-gcc` (`C:\msys64\mingw64`; the debugger harness `exe_boot.exe`, the bridge and the time shim are
built with it), pip `pefile capstone`.

**Data and settings.** Every run stages the unified data tree of `tools/open_data.py` (built from the installs into
`build/open_data/` the first time; hard links, the folders the game writes into are copied): the open tree
(`build/open_data/tree`: db text, glTF, PNG; `EE_HARNESS_OPEN_DATA=DIR` names another tree, whose stage then gets the
checkout's `data/db` and `data/ai`). There is no binary tree: the game reads only the open forms (docs/RUST_PLAN.md D9). A tree's
`Data/db` and `Data/ai` are refreshed from the checkout's `data/db` and `data/ai` when they changed (`open_data.py
sync`). No data.ssa and no original install is staged. The game's settings are a fresh `config.yaml` in
the stage per run, holding the run's pins (`audio.music.enabled=true`, `--pt-rate`; `config_yaml.py`); the file the game leaves is kept as
`build/boot/<stage>.session.config.yaml`. The game uses no registry: `exe_boot.c` stops a run on any registry write.

**x86_64 only.** The exe and every harness piece are x86_64 (`hbuild` refuses another image; `--x64` is accepted and
ignored). The harness names the game's symbols by their x64 decorations (`?gWorld@@3VEEWorld@@A`,
`?Enter@TSCriticalSection@@QEAAXXZ`, `GXTestReadFrame`). Offsets come from the build's `layout.json` (`hbuild`
checks it has 8-byte pointers). Exe addresses are passed as RVAs, so an ASLR image works too. Not ported:
`differential/` (VC6 layouts with 32-bit pointers; `--pt-sync`, `--pt-hash`, `--pt-watch` are refused).

**Self test** (no game; ~1 min): `python -I tools/harness/selftest/selftest.py` runs 40 guard cases (every guarded API:
files, registry, windows, processes, display, sockets, the test interventions) under `exe_boot.exe` and checks each
case's decisions and STOP, then the time shim, the bridge, the telemetry probe and the session plumbing on small x64
exes, and the fixture driver against a stand-in of the fixture's protocol (`selftest/fixture_standin.py`). It writes only below `build/boot/selftest*`, `build/boot/windowed_o_32` and
`HKCU\Software\EE-harness-selftest*`.

**Linux and macOS** (`posix_game.py`): neither the debugger harness nor the bridge exists there; the game carries the
bridge's UI fixture itself (`src/Empire Earth/Empire Earth/EETestFixture.cpp`, on only when `EE_TEST_UI` names a
directory) with the same ui-state.txt / test.command formats plus game telemetry. `posix_game.py --exercise
menu|random-game|ai-game` reuses ai_game.py's lobby options and dismiss table, plays in real time (no time shim; the
lobby's Very Fast speed), writes the game's settings to its own config.yaml (`EE_CONFIG`) and, on macOS, captures the
game window (`macos_window.swift` + `screencapture -l`). See its docstring.

## The LAN game gate (`lan_game.py`)

Two game instances in one slot play a LAN game through the game's LAN page, which runs on the lobby protocol
(docs/progress/lan-on-lobby-protocol-plan.md): the host's pocket lobby,
the discovery browser, the Internet's staging room, and the launch over the LAN sockets (33334 plus the slot's
offset, no relay). Pass: `RESULT PASS lan-game`; evidence `build/lan_game/<time>[-s<K>]/`.

```
python -I tools/harness/slot.py run --owner <branch> -- python -I tools/harness/lan_game.py --data TREE [--return-via-summary] [--leave-launch back|dissolve|tab|close] [--chat-smoke] [--direct-join] [--password-join] [--share-file saved] [--mods DIR [--joiner-without-mods]] [--mod-command] [--mod-screen] [--mod-map] [--computer ENTRY=AI]
```

- The run: the host opens the LAN page (its Direct Connect tab and Add dialog, Options with the lobby's name
  and port dialogs, Help), both set their LAN names, the host hosts, the joiner finds the game in the LAN
  list (or, `--direct-join`, adds `127.0.0.1` on the Direct Connect tab and joins by it) and joins, the joiner
  readies, the host starts, both play `--play-seconds` (physics advancing, the same players, multiplayer).
  `--leave-launch back|dissolve|tab|close`: the host leaves the lobby, its game or the program while its launch waits for a
  joiner that does not answer; the launch must be given up for good (POSIX only).
  `--return-via-summary`: the joiner quits through the pause menu and the post-game summary and is back on the LAN
  page, out of the game (its LAN session ended). `--chat-smoke`: a staging chat line each way.
  `--password-join`: a wrong password first (the refusal's message box), then the right one.
  `--share-file saved`: after the play the host saves the game (`GateShare`), both leave through the summary, and the
  host hosts a second game that plays the save. The joiner, on a second stage and with another file of that name, gets
  the file from the host's pocket lobby; after the launch its file must equal the host's, its own must be there as
  `GateShare (2).ees`, and both play again. `--joiner-orders`: the joiner's units gather and walk before the play, and
  both ends' game logs must hold the same orders, all the joiner's.
  `--mod-map`: the host chooses a random map and a map size (240 tiles) of a mod that the run stages; both machines
  must have a map of that size.
- `--ai-players N`: the host adds N computers through the staging room's slot lists. `--time-factor F` runs both ends
  F x real time, `--max-game-seconds S` plays to that game time.
- `--checksums`: both ends write the simulation's checksums after every physics tick (`EE_TEST_CHECKSUMS=<file>`, taken
  only with `EE_TEST_UI`; `EE_TEST_CHECKSUMS_EVERY=<n>`: every nth tick), the fields of EE-SIM's `--checksum-trace`:
  the tick, the game time, the random seed, the out-of-sync sum, the units, the computer players and the inputs. The
  run fails at the first tick that differs and names it and its fields. `--desync-check` shows that it can: after the
  play the joiner alone changes a unit (the fixture's `wound <form> <unit id> <hit points>`, test profile), and the
  comparison must find it at a tick after that. The game's own check compares less, once a communications tick, and
  removes the joiner.
- The fixture's line, from the LAN page's lobby service (`lan_protocol_live::lannet_line`; parsed by
  `parse_lannet`): `lannet protocol lobby page <0/1> ingame <0/1> hosting <0/1> found <n> direct <n> staging <n>
  ready <n> chat <n> file <0/1> dialog <0/1> launched <n> computers <n>`: the LAN page shown on the lobby protocol, in a LAN game,
  hosting its pocket lobby, the games the discovery browser found, the saved Direct Connect entries, the humans in
  the staging room and how many are ready, the staging chat lines, the room's saved game held, a dialog of the LAN
  page's (the Direct Connect form, a refusal, the saved-game list) open, the launches handed to the game, the computers in the staging room.
  While staged, the line also gives the host or joiner's acknowledged launch settings as `map_size`,
  `map_type` (the entry's place in the list), `resources`, `unit_limit`, `epoch_end`, `variant` (one-based) and
  `wonders`.
- `--silent-client`: a third player joins, and the joiner stops answering while the host still waits for the third one.
  The run records what the host and the third player see of the joiner's seat, and passes when both lose it and play on.
  It reads the fixture's `seats server <0/1> state <n> <kind>:<connected>:<name>...`: the eight seats of the game's own
  network session as this end has them (kind 1 human, 2 observer; state 0 open), absent without a session.
- The lobby's page and its own dialogs (the LAN name and port dialogs): the `lobby shown <0/1> screen <n>
  lan <0/1> login <0/1> modal <0/1>` and `lobbyview subview <page> dialog <kind>` lines. The screens' keys are the LAN
  screen's (`lan_*`), the dialogs' (`lobby_dc_*`, `lobby_error_back`, `lobby_file_*`) and the staging screen's (`ws_*`).
- `--lobby-only` (with `--password-join`, optionally `--launch-holds`): the run stops after the lobby's and the
  staging room's captures (with `--launch-holds`: the loading screens and the pause menu of a launched game held at
  one tick) for `iced_compare.py --exercise won` (the exercise keeps its name: the frozen references are filed
  under it). The comparison includes `--login-captures`. A loopback fixture first leaves the Internet page offline
  and then answers `GET /v1/info` on Retry so the host can open Login and Create Account. No account is submitted.
  The joiner still starts offline. The regular LAN exercise runs without this fixture.
  For `--launch-holds` the host chooses the original Small map, Tournament Low resources, 500 total units,
  Space Age, Standard variant and three wonders through the staging controls. The host opens each dropdown,
  clicks the row and waits for the lobby service to acknowledge that value. Both ends must observe the
  requested settings before capture.

## The Internet game gate (`internet_game.py`)

The lobby service's gate (docs/progress/lobby-protocol-plan.md, "Gates"). Linux, macOS and Windows; needs Docker
(the PostgreSQL of `tools/lobby_test_db.sh`, started if needed and left running) and cargo.

```
python -I tools/harness/internet_game.py                 # server + bots + relay (no game): runs now
python -I tools/harness/slot.py run --owner <branch> -- python -I tools/harness/internet_game.py --with-game --data TREE
python -I tools/lobby_server.py [--slot K]               # just the throwaway service, until Ctrl+C
build/rust/debug/ee-lobby-bot --help                     # the bot (also against a deployed server)
```

- **`tools/lobby_server.py`** (`LobbyServer`, a context manager): a fresh database in the test container (dropped at
  the end), `ee-lobby-server` on `127.0.0.1:37080 + 16 (K + 1)` in slot K (37080 unslotted) with `EE_LOBBY_*`
  (public URL `http://127.0.0.1:<port>/`, files and `lobby-server.log` in the evidence folder), ready when
  `/healthz` answers. The binaries are built into `CARGO_TARGET_DIR`, else `build/rust` (`--no-build` skips it).
- **`ee-lobby-bot`** (`crates/ee_lobby_bot`, only `ee_lobby_client`): a headless player scripted by flags
  (`--sign-up`, `--room`, `--say`, `--expect-chat`, `--host`/`--join`, `--ready`, `--launch`, `--relay`); one
  `BOT <step> ok ...` / `BOT <step> fail <why>` line per step, exit 0 when all passed.
- **The stages**, a `STAGE <name> PASS|FAIL` line each, then `RESULT PASS internet-game` or
  `RESULT FAIL internet-game <stage>`; evidence `build/internet_game/<time>[-s<K>]/` (`summary.json`, the bots'
  logs, the server's log):
  - now: `server`, then two bots: `signup`, `chat` (a room, both lines delivered), `host-join`, `ready`, `launch`
    (both receive their relay ticket), `relay` (the host sends `--relay-bytes` on the game and transfer streams, the
    joiner echoes, every byte checked);
  - `--with-game` (off by default): `game-signin`, `game-chat`, `game-host`, `game-join`, `game-launch`, `game-play`
    (two ends as `lan_game.py`'s, `config.yaml` `lobby.server` = the local service and
    `lobby.allow_insecure_loopback: true`, 60 s of play, physics advancing on both). They pass (2026-12-16,
    Linux under `xvfb-run`): the session is made from the service's staging room and runs over the relay. Then
    (unless `--no-return`) `game-return` (the joiner, then the host, leave through the pause menu and the post-game
    summary: both back in the lobby, signed in, in the room, out of staging, `away 0`) and `game-again` (a second
    game hosted, joined, launched, `--again-seconds` of play), and `game-logout` (in a third game's room the joiner,
    then the host from the Lobby tab, press Logout and OK). `game-launch` fails when a player starts as an observer
    (dropped at the start).
  - `--share-file saved` (with `--with-game`, not with `--no-return`; the default run is unchanged): `game-save`
    (the host saves the first game from the pause menu as `GateShare`), then in `game-again` before its launch
    `game-file`: the host picks it in the staging room (Game Type -> Saved Game, its row, Load), both ends then hold
    it (`file 1`) and the server counts both (`files 2`) with nobody ready across the change; the saved file is
    deleted before the launch, which writes it again from the lobby's bytes (checked), and the second game plays on
    from the save (its PTs start past the first game's). The joiner runs from its own stage
    (`build/fixture_game/<stage>-joiner`, `fixture_game.second_stage`): every player writes a multiplayer save, and
    two in one folder collide ("Error Creating File"). Its copy is deleted before the share, and after the launch
    it must equal the host's file. It passes (2026-12-17, Linux under `xvfb-run`). A retail
    scenario cannot be the shared file here: every Art of Conquest scenario has one player for people (the start
    refuses the room's two, `IDS_THERE_ARE_TOO_MANY_PLAYERS_TO_PLAY`).

**What the game stages need from the game's fixture** (`crates/ee_game/src/fixture/`, written as the screens are
wired; `internet_game.py` already drives these names):
- a snapshot line `lobbynet signedin <0/1> room <0/1> chat <lines> games <n> staging <players> ready <n>
  launched <n> away <n> file <0/1> files <n>` from the lobby client's model (`parse_lobbynet`): signed in, in a
  room, room chat lines received, games in the list, humans in this player's staging, of them ready, the launch
  events received, the room's members the server shows in a game (staging or playing), whether this player holds
  the staging room's file, and the room's people the server counts as holding it;
- `iclick`/`itype` on these iced keys (all on the lobby screens): `lobby_tab_internet`, `lobby_login_username`,
  `lobby_login_password`, `lobby_login_submit`, `lobby_chat_input`, `lobby_chat_send`, `lobby_tab_game`,
  `lobby_game_refresh`, `lobby_game_host`, the create-game dialog's `lobby_create_name` / `lobby_create_ok`, a game list row `lobby_game_<i>`,
  `lobby_game_join`, the joiner's `ws_ready` (the host has none: the server waits only for the others) and the
  host's `ws_launch`; for `--share-file`: `ws_game_mode` (Game Type, whose click opens a drop-down list: `ichoose` in `lan_game.py`), the file list's `lobby_file_row_<i>` and
  `lobby_file_load`, and in the game the HUD's `hud_options`, the pause menu's `save_game`, the save screen's
  `save_name` and `save`;
- after the sign-in, the client joins a room by itself (the default room) so `room` becomes 1, as the original's
  lobby did;
- the telemetry the LAN gate reads (`comm ... multiplayer 1`, PTs) once the game runs over the relay.

## Status

| Part | State |
|---|---|
| staging, registry, `exe_boot.c`, presentation bridge, silent mixer, RDP proxy, telemetry (`game_state_probe.py`), `--exercise tour/settings/random-game`, `--play-seconds` | ported |
| `--exercise ai-game`, `--time-factor`/`--no-render` (time shim), `--seed`, `--no-human-defeat` | ported |
| all of the above, x86_64 only | self-tested; tour + 120 s play and the seeded 2-AI game pass |
| `human/` (`human_input.c`: ~90 offsets, Dinkum deque internals read raw) and so `--human-script` / `EE_HUMAN_LOCKSTEP` | not yet |
| `differential/` (`layout.py`, `ptsync.h`, `ai_layout.py`, `sampler.py`) | not yet |
| `mp_game.py`, `save_load.py`, `scenario_game.py`, `synth_scenario.py`, `game_batch.py`, `play.py` | not yet (they still name i686 symbols and VC6 addresses) |
| `mouse_stalls.py` | Linux only (XTest and the X server's picture) |
| `ubsan_minimal.c` | the recovering handlers of `build.py --sanitize-null` builds |
| `fixture_game.py`, `fixture_driver.py` (the gates; no layout, no debugger) | menu, tour, random-game, ai-game; self-tested against `selftest/fixture_standin.py` |

`fulllink_locator.py` and `windowed_overlay.py` remain only for their helpers (`LinkMap`, `test_output`).
