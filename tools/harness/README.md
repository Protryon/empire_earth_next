# tools/harness: the live-game test harness

**The gates' path: the fixture driver** (`fixture_game.py`, `fixture_driver.py`; docs/RUST_PLAN.md R5a.7). It runs
the test-profile exe directly, with the game's own UI fixture (`crates/ee_game/src/fixture/`,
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
| frames (rendering checks) | `frame.request` -> `frame.bmp`, the next presented frame, on every system. On Windows, when the read-back fails, the game window captured with `PrintWindow` instead |
| GX errors | stderr `debugstring GX: wgpu error ...` (the renderer's log lines), counted in `summary.json` `gx_errors` |
| computer players, samples, the end | the game log `Logs/game-*.log` (EE-GAME lines), copied into the evidence |
| the switches taken | stderr `TEST UI clock factor N/D`, `TEST UI seed S` |
| input check | F3 posted to the game window (`WM_KEYDOWN/UP`), the pause read from `comm ... paused` |

The switches are environment variables the fixture takes only with `EE_TEST_UI` (`fixture::poll::configure`, at
the program's start): `EE_TEST_TIME_FACTOR` (the harness clock, `crates/ee_base/src/plat_core/sim_clock.rs`: the platform
layer's clocks run F x real time and its sleeps, timers and wait timeouts 1/F),
`EE_TEST_SEED` (`--seed`), `EE_TEST_NO_HUMAN_DEFEAT`, `EE_TEST_CHECKSUMS` ("The LAN game gate"), `EE_TEST_INSTANCE` (the single-instance
mutex's name) and `EE_TEST_PORT_OFFSET` (the harness slot's ports, below); `--no-render` is GX's `EE_GX_NULL3D`.

```
python -I tools/harness/fixture_game.py --exercise tour --input-check --play-seconds 120 [--data TREE]
python -I tools/harness/fixture_game.py --exercise ai-game --ai-players 2 --map-size Small --difficulty Hard \
       --max-game-seconds 600 --time-factor 32 --no-render --seed 2 --pt-rate 40 [--data TREE]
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
and the differential tools. `posix_game.py` is the same core with macOS captures.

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
| the game's port 33334 (bound by the local server in single player too) | + 16 (K + 1) (`EE_TEST_PORT_OFFSET`) |
| the LAN discovery port 8585 (bound with address reuse: every game on it sees every LAN game) and the host's pocket lobby port 8888 | + 16 (K + 1) (`lan_port`), so a slot's LAN list shows only its own games; the default game name is `lantest<K>` |
| the stage (exe, data links, `config.yaml`, `Logs/`) | `build/fixture_game/stage-s<K>` |
| the evidence directories (named by the start second) | `build/fixture_game/<time>-s<K>`, `build/lan_game/<time>-s<K>` |
| legacy `game_session.py` | `--instance K+1` (its stage `windowed_f_<K+1>`, the debugger's mutex bypass and port offset, the same 16 (K + 1)) |

Not shared: window lookups and captures go by the game's process id, input is posted to its window or sent through
its fixture, and the fixture directory is the run's own. A LAN game's two ends share one slot (one stage, one port
offset: the joiner reaches the host's game port by its own offset). The timing checks (F3 pause, scrolling, the
orders) wait on the game's telemetry, but a loaded machine still slows them: keep N at 3.

## Checks and logs for every driver

The tour and random-game exercises check the rendering of the gameplay frame and (from `--play-seconds 10`) of
the play frame: the game view must be lit and varied, the mini map must show terrain
(`session_exercise.check_rendering`, thresholds in PORT_LEARNINGS.md "x87 range"; evidence `rendering.json`).
`EE_RENDER_STATS=<n>` in the environment makes the renderer log its draws every n frames (in the session log).

**The human command log** (TEST ONLY; the game log, on in every normal game, config.yaml debug "Game Log"): one
`EE-GAME <ms> p<n> order verb=<verb> units=<n> classes=<class>:<n>,... ids=<id>,... [target=<id>:<class>:p<owner>
@<x>,<y>] [at=<x>,<y>] [class=|tech=<name>] [queued=1] [forced=1]` line per human order as it executes in the
lockstep (the same in multiplayer and replays), and `EE-GAME <ms> p<n> select units=...` when a
human's selection changes. The verbs and fields are in `crates/ee_sim/src/units/orders/order_log.rs`. It only reads; the sim (no game
log) is unchanged by it. Off in the headless simulation.

**AI decision trace** (docs/Ai/AI_RESEARCH.md stage 0). `EE_AI_TRACE=1` in the environment makes the
game write one `EE-AI` debug string per computer-player decision (`crates/ee_sim/src/ai/next_trace.rs`); `EE_AI_CHEATS` keeps only the
named AI cheats (`none` turns every one off; sets separated by `/` go to the players in turn from player 1, the idle
human, so `none/all` makes p2 cheat and p3 honest; TEST ONLY). `EE_AI_DEMAND` (`0`, `1`, or per player
as `0/1`) overrides the personalities' `economy.demand_split` (TEST ONLY). `EE_AI_EXP` names experiments per player the same way
(`crates/ee_sim/src/ai/personality.rs`; `ai_scorecard.py --key exp`; `nomilitia`, `nomtower`, `noprearmy`, `nofish`, `nofoodeco`, `nogoldfix`, `nonavalflee`, `noprepeace` and `nostone` turn off the personalities' `military.militia`, `military.militia_towers`, `military.prehistoric_army`, `economy.coast_fishing`, `economy.forage_patches`, `economy.claim_needed`, `military.naval_flee`, the Prehistoric peace and `epoch_pressure.stone_span`; `oldpatches` keeps forage_patches without the §8.28 claim range,
patch settlements and site towers). `ai_trace.py extract|compare|summary` reads them from a
session log; `compare` is the determinism check (two runs of one seed must print the same lines). For many games use the
headless simulation: `tools/sim_bench.py` (docs/DEVELOPING.md "Testing").

**Data and settings.** Every run stages the unified data tree of `tools/open_data.py` (built from the installs into
`build/open_data/` the first time; hard links, the folders the game writes into are copied): the open tree
(`build/open_data/tree`: db text, glTF, PNG; `EE_HARNESS_OPEN_DATA=DIR` names another tree, whose stage then gets the
checkout's `data/db`, `data/lang` and `data/ai`). There is no binary tree: the game reads only the open forms (docs/RUST_PLAN.md D9). A tree's
`Data/db`, `Data/lang` and `Data/ai` are refreshed from the checkout's when they changed (`open_data.py
sync`). No data.ssa and no original install is staged. The game's settings are a fresh `config.yaml` in
the stage per run, holding the run's pins (`audio.music.enabled=true`, `--pt-rate`; `config_yaml.py`). The game uses no registry.

**Self tests** (no game). On every system: `python3 -m unittest discover -s tools/harness/selftest` (seconds; the
drivers' parsers and checks). On Windows, about 1 minute and with MSYS2's gcc:
`python -I tools/harness/selftest/selftest.py`, which runs the 40 guard cases of the debugger harness, the time shim and
the bridge. Its state probe needs the C++ record layouts, so the run stops there with `KeyError: 'no layout for class
EEPhysics'`; every case before it must print `PASS`. The parts after it run by name: `--only fixture,slot` tries the
fixture driver against a stand-in of the fixture's protocol (`selftest/fixture_standin.py`) and the slots.

**Linux and macOS** (`posix_game.py`): the same fixture and the same driver code. `posix_game.py --exercise
menu|settings|ui-captures|random-game|ai-game` reuses ai_game.py's lobby options and dismiss table, plays in real time (no time shim; the
lobby's Very Fast speed), writes the game's settings to its own config.yaml (`EE_CONFIG`) and, on macOS, captures the
game window (`macos_window.swift` + `screencapture -l`). See its docstring.

## The LAN game gate (`lan_game.py`)

Two game instances in one slot play a LAN game through the game's LAN page, which runs on the lobby protocol
(docs/progress/lan-on-lobby-protocol-plan.md): the host's pocket lobby,
the discovery browser, the Internet's staging room, and the launch over the LAN sockets (33334 plus the slot's
offset, no relay). Pass: `RESULT PASS lan-game`; evidence `build/lan_game/<time>[-s<K>]/`.

```
python -I tools/harness/slot.py run --owner <branch> -- python -I tools/harness/lan_game.py --data TREE [--return-via-summary] [--leave-launch back|dissolve|tab|close] [--leave-room] [--chat-smoke] [--direct-join] [--password-join] [--share-file saved] [--mods DIR [--joiner-without-mods]] [--mod-command] [--mod-screen] [--mod-map] [--computer ENTRY=AI]
```

- The run: the host opens the LAN page (its Direct Connect tab and Add dialog, Options with the lobby's name
  and port dialogs, Help), both set their LAN names, the host hosts, the joiner finds the game in the LAN
  list (or, `--direct-join`, adds `127.0.0.1` on the Direct Connect tab and joins by it) and joins, the joiner
  readies, the host starts, both play `--play-seconds` (physics advancing, the same players, multiplayer).
  `--leave-launch back|dissolve|tab|close`: the host leaves the lobby, its game or the program while its launch waits for a
  joiner that does not answer; the launch must be given up for good (POSIX only).
  `--leave-room`: no match. Leave Game and Dissolve Game ask first: the run answers with Escape, Cancel and OK, and has
  the question open while the host kicks the player and while the host ends the game.
  `--return-via-summary`: the joiner quits through the pause menu and the post-game summary and is back on the LAN
  page, out of the game (its LAN session ended). `--chat-smoke`: a staging chat line each way.
  `--password-join`: a wrong password first (the refusal's message box), then the right one.
  `--share-file saved`: after the play the host saves the game (`GateShare`), both leave through the summary, and the
  host hosts a second game that plays the save. The joiner, on a second stage and with another file of that name, gets
  the file from the host's pocket lobby; after the launch its file must equal the host's, its own must be there as
  `GateShare (2).ees`, and both play again. With `--checksums` each game is compared separately. The second
  game's byte offsets in each log and its results are in `summary.json` under `again`.
  `--joiner-orders`: the joiner's units gather and walk before the play, and
  both ends' game logs must hold the same orders, all the joiner's.
  `--mod-map`: the host chooses a random map and a map size (240 tiles) of a mod that the run stages; both machines
  must have a map of that size.
- `--check-citizens` adds two computers and sets the host, joiner and first computer to 12, 7 and 8 citizens.
  The other computer keeps 5. Both logs must show those four counts in the first second of play.
  This also enables `--checksums 1` by default.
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
- `--lost-client silent|leaves|kicked|desync`: two more players join, and the joiner stops answering or leaves while the host
  still waits for the last one, or the host kicks it from the staging room. The run records what the host and the third
  player see of the joiner's seat, and passes when both lose it and the three play on.
  With `--lost-in-play` all four play for 15 s before the joiner is lost: it stops answering (`silent`), its window is
  closed (`leaves`), it leaves by the pause menu (`exits`), or it resigns first (`resigns`). The others' game may
  stand still for up to 200 s and must then run for `--play-seconds`: at least 10 PTs a second, and no pause over 5 s.
  The lost player must have become an observer, as a player removed from a running game does. `summary.json` has each
  end's longest standstill and when it saw the player removed (`stalls`).
  `desync` (only with it): the joiner alone changes a unit, so the host removes it as out of sync. It must have the
  message about that within 20 s, still have it 95 s after it changed the unit, and be no host then; OK takes it out of
  the game.
- `--close-window room-joiner|room-host|play-joiner|play-host[-silent]`: the joiner or the host closes its window, in the
  room or after 15 s of play; with `-silent` the other one is stopped and answers nothing. The closed program must have
  ended by itself within 2 s, and in the room the other one must see it go. `leaves` above and below checks the time too.
- `--scenario FILE`: both play this scenario (`.scn`, two open players). With `--skip-cinematic [escape|f1]` it must open
  with a cinematic lasting over 20 s. The joiner's key must leave it running at both ends and the host's key must
  end it at both, even with an OK notice over the game. The default key is Escape.
- `--dialogue host|joiner|everyone|voice|notice|resume` makes a two-seat scenario in the stage from the installed
  Pacific campaign. It compares checksums at every tick by default. The first three exercise a cinematic waiting on
  a line addressed to one or both players. The `voice` case puts a seven-second silent WAV on the host alone and
  makes the last of 130 speech effects use it. Both players must wait for it. With `notice`, both see the OK box
  before testing Escape (or `--skip-cinematic f1`). With `resume`, the host saves during a private message with a
  broadcast still queued. Both players reload the shared save and must reach and finish the next cinematic. Use
  normal speed for this test. The driver requests 13 seconds of play before the save and samples every five seconds.
- `--dialogue migration` opens a third seat. The host closes its window while a cinematic waits for a line.
  The two remaining players must see the former host become an observer and the cinematic end. In a second
  cinematic the client's Escape must leave the scene running and the new host's Escape must end it for both.
  Pass `--skip-cinematic f1` to use F1. The client then gives orders. Both games must execute the same orders
  and agree on every common tick, including the change of host. Run on Linux with X11 at normal game speed.
- `--lost-host leaves|exits|crash` starts three players. After 15 s the host closes its window, uses Exit game
  or dies without warning. In the last case the driver kills its own host process and enables checksums.
  Within 240 s one of the others must be the host and the other its client. They play `--play-seconds`
  without a pause of over 5 s, and then an order of the new client must run at both. With `--checksums` their ticks are
  compared, those after the change of host included. `summary.json` has what each saw (`seen`) and its longest
  standstill (`stalls`), also when the run fails. If the new host makes a survivor an observer, the run
  fails immediately and records the lost seats and any first checksum difference.
  `--lost-client` and `--lost-host` read the fixture's `seats server <0/1> state <n> <kind>:<connected>:<name>...`:
  the eight seats of the game's own network session as this end has them (kind 1 human, 2 observer; state 0 open),
  absent without a session.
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
- **`ee-lobby-bot`** is a binary target in [ee_lobby_client](../../crates/ee_lobby_client/src/bin/ee-lobby-bot). Script the player with flags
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

## The debugger harness (cannot run any more)

`game_session.py`, `exe_boot.c`, `hbuild.py`, `layout_gen.py`, `presentation_bridge.c`, `timeshim.c`, `ai_bench.py` and
what they import are the first harness: a debugger that found the game's records by the C++ build's layouts and its
functions by their mangled names. It needs `build/clang-test` from the C++ build, whose tools are gone, so
`tools/gates.sh --legacy` stops at once. It has been out of the gates since 2026-12-03. The code stays, unused, until its
guards (registry writes, files outside the stage, sockets other than loopback) are in the fixture driver. Never ported to
this repository's builds: `human/`, `differential/`, `mp_game.py`, `save_load.py`, `scenario_game.py`,
`game_batch.py`, `play.py`. How it worked is in this file's history
(`git log -p -- tools/harness/README.md`).

Some of its files are in use: `session_exercise.py` (the rendering checks), `ai_game.py` (the lobby's options),
`config_yaml.py`, `ai_trace.py`, `synth_scenario.py` (the editor tour), `timeshim.py` (it reads `--time-factor`), and
`exe_boot.py` for the data tree.
