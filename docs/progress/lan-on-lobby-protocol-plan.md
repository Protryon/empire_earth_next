# LAN on the lobby protocol

Goal: LAN and Direct Connect games run on the new lobby protocol (docs/progress/lobby-protocol-plan.md), so the
ported WON stack (`ee_won_lobby`, `ee_won_net`, `ee_won_core`: about 82,500 lines and 1,186 `unsafe {}` blocks)
can be deleted.

## Today (2026-12-17)

- **Discovery**: a UDP broadcast on 8585 (`ee_won_lobby` `lan.rs`: summary, keep-alive, removed, query), a summary
  every 30 s, a game dropped after 30 s unseen. Pings by the WON PingLogic over UDP.
- **The room**: the host's own lobby process is the authority. Joiners hold plain TCP connections to its lobby port
  (8888, no encryption) carrying three nested message layers: the LAN channel (`lan.rs`), staging (`staging.rs`:
  join, ready, start, kick, dissolve) and the EE game layer (`eegame.rs` 0x64-0x6a: options, slots, full state,
  connect status, cancel). The room state is clients, 8 slots (state, team, colour, citizens, observer, transfer %),
  16 options, chat (whisper, team) and the game file. There is no civilization in the room.
- **Peer auth**: only Direct Connect with `CDKeyCheck` (on by default). It needs a WON certificate from the WON
  auth servers, which no longer exist, so it cannot work today. It was an anti-piracy check and protected nothing
  after the join.
- **Files**: saved games only, served by the host on TCP 8889 (`eexfer.rs`), checked by size and checksum.
- **Launch**: already `ee_net` (`ServerNew`, 33334 datagrams and 33335 transfer through `tokio_host`), filled from
  the room by `eeglue::fill_game_options`. The connect status goes back over the WON channel (0x68/0x69).
- **Direct IP**: the Direct Connect tab is the LAN room over a typed address. `-hostgame` / `-joinbyip` bypass WON
  entirely.

The Internet path already does what LAN needs after the room: `won_glue/internet.rs` makes the session from a
`Plan` (options filled before the server's threads start) and `internet_launch.rs` waits for the connections without
the WON channel.

## The design: a pocket lobby in the host

The LAN host runs a small lobby server in its own process: the same `/v1` game, staging, event-stream and file
API as `ee_lobby_server`, with the same staging rules, but in memory, with no accounts and no PostgreSQL. Joiners
reach it with the same `ee_lobby_client`, so the game's lobby screens, `LobbyService` and the staging screen are
the Internet ones. Only these differ:

| | Internet | LAN / Direct Connect |
|---|---|---|
| Server | `ee_lobby_server` (PostgreSQL) | the host's pocket lobby (in memory) |
| Identity | an account (email, password) | the LAN name; the pocket lobby issues a session token on join |
| Finding games | `GET /v1/games` | UDP discovery (LAN) or a typed address (Direct Connect) |
| Transport | HTTPS behind a proxy | plain HTTP on the LAN |
| Game traffic | the relay | direct sockets (33334; 33335 went with the engine's file transfer) |
| Files | `/v1/files` on the server | `/v1/files` on the pocket lobby (replaces 8889) |

Why this design rather than a new peer protocol: it keeps one staging model, one client, one set of screens and one
set of tests. The staging rules are already in memory and free of the database (`ee_lobby_server/src/games/store.rs`).

## The owner's decisions (2026-12-17: all accepted)

1. **Drop the CD-key peer auth** (recommended): it cannot work without WON, and nothing else depends on it.
2. **No accounts on LAN** (recommended): a LAN name, as today; the pocket lobby's session token is valid only for
   that game.
3. **Plain HTTP on the LAN** (recommended): as today's lobby TCP. The game's own traffic is unchanged. A shared
   game password, if set, is checked by the pocket lobby.
4. **Ports**: keep 8585 (discovery) and 8888 (the pocket lobby), drop 8889 (files move into the pocket lobby). The
   harness offsets by slot stay.
5. **Drop the LAN-only subnet check** (a joiner whose IP's first two bytes differ is refused): recommended, since
   Direct Connect already skips it.
6. **Internet discovery stays as is**: the pocket lobby is never listed on an Internet server.
7. **Reserved seats in the protocol** (owner decision 2026-12-17, after the file picker): `ee_lobby_api` keeps the
   additions the saved game's seats needed: `SlotKind::Reserved`, `reservedName` on `Slot` and `SlotPatch`, and the
   problem `not_in_saved_game`. The Internet server and the pocket lobby serve them alike (`ee_lobby_rooms`).
8. **Share refusals keep the original's titles where it had them** (owner decision 2026-12-17): an unreadable file
   (`ErrorReadingFile`) and a seated player missing from the saved game (`PlayerNotInGame`) stay under the original's
   "Load Game Error" (`LoadGameError`), as `EELobbySetupSavedGame` showed them. The new titles ("Too Many Players",
   "File Not Shared") are only for refusals the original never had.

## Status

- **L1** (2026-12-17, done): `crates/ee_lobby_rooms` holds the model (`Game`, `Games`, `Member`: an id and a name,
  no account), every staging rule as a method on `Games` (`host`, `join`, `leave_game`, `kick`, `dissolve_by`,
  `update_settings`, `update_slot`, `set_ready`, `chat`, `launch_file` + `launch`, `check_upload`,
  `mark_has_files`, `list`) returning a `RoomError` (a `Problem`), the `Outbox` of (`Audience`, `Event`) and
  presence changes, and `SharedGames` (publishes under the lock). The server keeps its handlers (parsing, auth),
  the event hub, presence, the relay tickets (a closure given to `launch`) and the PostgreSQL files. Its tests are
  unchanged; the rules have their own tests (`ee_lobby_rooms/tests/rules.rs`).
- **L2** (2026-12-17, done): `crates/ee_lobby_pocket`, the pocket lobby; the LAN join and the direct launch in
  `ee_lobby_api` and `ee_lobby_client` (details under L2 below). L4 starts it and signs the host in with
  `host_session`; L5 launches from `Launch::direct`.
- **L4** (2026-12-17, done): `LobbyService::lan` (host a pocket lobby, join one by LAN name, `Connection::InLan`)
  and the game's LAN page on it behind `lan.protocol: lobby` (default `won`); the launch is handed to
  `iced_ui::lan_launch::DirectLauncher`, which L5 implements (details and "For L5" under L4 below).
- **L5** (2026-12-17, done): LAN and Direct Connect games launch on the lobby protocol, `lan.protocol` defaults to
  `lobby`, and `lan_game.py` drives the new LAN page (details and "For L6" under L5 below).
- **L6** (2026-12-17, done): WON is deleted. `ee_won_lobby`, `ee_won_net` and `ee_won_core` are gone (81,889 lines,
  1,187 `unsafe {` blocks; the workspace went from 1,021,926 lines / 1,689 blocks to 940,470 / 501), with the
  `lan.protocol: won` switch, the WON LAN room's paths, the fixture's `wonhold` / `woninternet` / `wongametype` and
  `lan_game.py --won`. What the game still took from them is `crates/ee_game/src/lobby` (2,774 lines, no `unsafe`;
  details under L6 below).
- **Files** (2026-12-17, done, branch `lobby-file-picker`): the staging room's file picker for the Internet and the
  LAN alike, and a multiplayer saved game's seats:
  - The host's Game Type -> Saved Game or Scenario lists `Data\Saved Games\*.ees` or `Data\Scenarios\*.scn`
    (`lobby::game_files`; one list for both pages: the LAN page's own L5 list and `LanSession::share_saved_game`
    are gone); Load sends `LobbyAction::ShareFile` with the slot patches that seat the room for it. The combo cycles
    on click, so it shows the type being picked until a file is shared (`ProtocolLobby::picking`): Random Map ->
    Saved Game (list) -> Scenario (list) -> Random Map.
  - Joiners see the file's name and their fetch's progress (`LobbyState.download`, from
    `LobbyClient::download_file_with_progress`) in the file transfer rows. Ready needs the file: `ee_lobby_rooms`
    refuses `set_ready(true)` without it (`files_missing`), so the server and the pocket lobby agree.
  - A saved game's seats follow `EELobbySetupSavedGame`: a seated player keeps their slot with their saved team and
    colour (a seated player missing from the save refuses it, `PlayerNotInGame`); the other saved players take the
    free slots in order: a computer, an open or closed slot, or a seat reserved for a saved human's name.
    `ee_lobby_api` gains `SlotKind::Reserved` and `reservedName` (on `Slot` and `SlotPatch`) and the problem
    `not_in_saved_game`; `ee_lobby_rooms` seats only that player in a reserved seat (others get
    `not_in_saved_game`), gives the seat back when they leave, refuses the launch while one is empty, and frees
    them when the game type changes. The launch maps room slot `i` to game player `i`, as `EELobbyFillPlayers`.
  - A scenario seats the room's humans and observers on its own open players (`EEGameState::Create`): more people
    than it has players crashed the load (`set_player_name_from_slot` on a missing player). Its count is read from
    the header as the original's `EECheckSavedGameOptions`; the share is refused with
    `IDS_THERE_ARE_TOO_MANY_PLAYERS_TO_PLAY` when the room has more people, the open slots past it are closed, and
    the host's Start is refused the same way when an observer joined after. Every retail Art of Conquest scenario
    has one such player.
  - `internet_game.py --share-file saved`: the host saves the first game, the second is played from it through
    the picker (README "The Internet game gate"). Not carried: a saved player's starting citizens and a saved
    observer's being one (a reserved seat is a player's).
  - Follow-ups (2026-12-17, branch `lobby-share-followups`): the owner approved the reserved seats (decision 7);
    `EEGameState::Create` refuses a scenario load with more people than open players (the lobby's message, no NULL
    player read); the share carries the file's seats and the service plans them from the room it changes
    (`ee_net::lobby::seats`), planning once more when someone joined meanwhile, so the stale-view refusal is gone;
    each share refusal has its own title and text (`LobbyNotice::ShareRefused`).
## Phases

- **L1. The staging rules in a shared crate** (`ee_lobby_rooms`): `ee_lobby_server/src/games/store.rs` and the
  rules in `handlers.rs` move to a crate with no axum or sqlx. The server keeps its handlers, events, presence and
  PostgreSQL files behind small traits. Its tests stay green.
- **L2. The pocket lobby** (a crate or `ee_net::lobby::pocket`): an axum app on the LAN host serving `POST
  /v1/lan/join` (name, password -> a session token), the game, staging and chat routes, `GET /v1/events` (SSE with
  resume) and `/v1/files`, on L1. Tests drive it with `ee_lobby_client`, as the server's e2e tests do.
  - Status (2026-12-17): done in `crates/ee_lobby_pocket`. `PocketLobby::start(PocketConfig, &Handle)` (bind,
    default `0.0.0.0:8888`, the caller adds the harness offset; game name, host name, password, players, identity,
    settings, the game ports a launch names, `PocketLimits`) -> `url`, `port`, `game_id`, `host_session` (the host's
    own `LanSession`: `LobbyClient::use_lan_session`), `summary`/`staging` (for L3's announcement), `changes` (a
    watch) and `shutdown` (joiners get `removed_from_game` `dissolved`, then `session_ended` `server_shutdown`).
    API additions (`ee_lobby_api`, openapi.yaml): `POST /v1/lan/join` (`LanJoin` -> `LanSession`), `ServerInfo.lan`,
    and `Launch.route`: `Relay {ticket, relay}` (the server, wire unchanged) or `Direct {direct: {host, gamePort,
    transferPort}}` (the host's address as that player reached the pocket lobby). Client: `LobbyClient::for_lan`
    (plain HTTP to any address), `lan_join`, `lan_member`; `RelayConnection::open` refuses a direct launch. Names
    are unique case-insensitively, a kicked name cannot rejoin, leaving or a kick ends the session, a joiner with
    no event stream for 30 s in staging leaves; files are in memory (64 MiB, 4 files). Unserved routes: 404.
- **L3. Discovery**: a UDP announce, query and removal on 8585 carrying `ee_lobby_api::GameSummary` and the pocket
  lobby's port (versioned, postcard or JSON). A browser that keeps games for 30 s; pings measured to the pocket
  lobby (`/healthz`). It can run in parallel with L1 and L2.
  - Status (2026-12-17): done but the pings, in `ee_net::lobby::discovery`. Datagrams `EELD`, version 1, a kind
    (1 announce: JSON `{game: GameSummary, options: {mode, mapType, startEpoch}, lobbyPort}`; 2 removed: the
    lobby port; 3 query), at most 1,200 bytes; another version or a malformed datagram is skipped. `Advertiser`
    (start, `update`, drop sends removed) and `Browser` (`poll`, `games`, `refresh`, keyed by sender IP and lobby
    port, 30 s expiry); both bind 8585 + the harness offset (`lan_port`) with address and port reuse. Tests unicast
    on loopback; an ignored test checks a host and a browser sharing a port by broadcast. The `/healthz` ping is
    left to L4, once L2's pocket lobby serves it.
- **L4. The game's LAN lobby on `LobbyService`**:
  - a LAN mode of `LobbyService`: the server URL is the pocket lobby's, the sign-in is the LAN join;
  - the LAN browser screen (`lan_lobby.rs`) fed by L3, and Direct Connect by a typed address and the saved list;
  - the staging screen is the Internet one;
  - hosting starts the pocket lobby in-process.
  - Status (2026-12-17): done behind `lan.protocol: lobby|won` in `config.yaml` (default `won`: the WON LAN lobby
    and its harness are unchanged).
    - `ee_net`: `LobbyService::lan(version, &NetHandle, LanSetup)` (`LanSetup::game()`: the pocket lobby on
      `0.0.0.0:lan_port(8888)`, the game ports `lan_port(33334/33335)`, discovery `DiscoveryConfig::lan()`).
      `LobbyAction::HostLan(LanHost)` starts the pocket lobby, signs the host's client in with `host_session` and
      announces `summary`/`staging().settings`/`port` (again on `changes()` and on every staging revision);
      `LobbyAction::JoinLan(LanJoinRequest)` is `for_lan` + `lan_join` + `join_game` (a refused game join signs out
      again) on `found_lobby_url(FoundGame.lobby)` or `lobby_url("host[:port]")` (8888 plus the offset by default).
      The session is `Connection::InLan { member }` (no account: `account()` is `None`, `lan_member()` is set);
      leaving (the host's leave dissolves), a kick, the session's or stream's end, or 15 s of a lost stream end it
      (`SignedOut`, the pocket lobby shut down). Account and room actions are refused in LAN mode
      (`NotConfigured`), the LAN ones outside it. `discovery::Pings`: `GET /healthz` round trips every 10 s.
      `lobby::lan` also reads `lan.protocol` and the saved Direct Connect list `lan.direct`
      (`address name; address name`: WON's own list lives in its binary prefs). Tests: `tests/lan_service.rs`.
    - `ee_game`: `won/lan_backend.rs` (`LanBackend`: the `LobbyBackend` over the LAN-mode service; the screens'
      "me" is `LobbyState::lan_member`), `won/lan_protocol.rs` (`LanLobby`: the browser's rows from the L3
      `Browser` and the saved list, Join/Host by the WON LAN name, the Direct Connect Add dialog, Remove; the
      tabs, Options, Help and Exit still go to `lanview`), `won/lan_protocol_live.rs` (the live host: the browser
      and pings, the staging screen is `ProtocolLobby`'s with the LAN chrome, `lannet_line()` for the fixture),
      `won/lan_launch.rs` (the launch hook).
  - For L5:
    - Implement `lan_launch::DirectLauncher` in `won_glue/internet.rs` and `lan_launch::install` it at start-up
      (the `TODO(L5)` lines): `DirectLaunch` carries the `Launch`, the host's address and game ports as this player
      reached the pocket lobby, the staging room and this player's id. Until then a launch is only logged.
    - The fixture: `lan_protocol_live::lannet_line()` (`lannet protocol lobby ingame hosting found direct staging
      ready`) is not yet printed by `EETestFixture`; the screen keys are the WON LAN screen's (`lan_game_row_N`,
      the create form, the Direct Connect dialog).
    - While `lan.protocol: lobby`, the WON lobby's own LAN discovery still runs on the LAN page (its 8585 socket
      beside the browser's; a failed browser bind is retried every 5 s) and the WON lobby still owns the page's
      tabs, Options, Help and the LAN name: stop its discovery when switching over.
    - Saved games are not uploaded to the pocket lobby yet (the staging screen's file choice is the Internet's).
    - Flip the default (`lan::LanProtocol::default`) to `Lobby` once the gate passes on it.
- **L5. Launch**: `internet.rs`'s session becomes the one launch for both paths, with a route: the relay (Internet)
  or an address (LAN, Direct Connect). The connect wait is `internet_launch.rs`'s. Saved games come from
  `/v1/files`.
  - `tools/harness/lan_game.py` moves to the new screen keys and fixture lines.
  - The LAN and Internet gates both pass.
  - Status (2026-12-17): done; `lan.protocol` defaults to `lobby` (`won` still selects the WON LAN lobby).
    - The launch: `iced_ui/won/internet_launch.rs` became `lobby_launch.rs`, the one launch of both routes: an
      Internet launch opens the relay first (unchanged); a direct one (`begin_direct`, the installed
      `DirectLauncher`, `lan_launch::install` when the LAN service starts) keeps `tokio_host`'s LAN sockets: the
      host's server (`won_glue::internet::session::host_game`, options and players filled before its threads
      start; `relay_host::admit_peers` is a no-op without a relay) listens on 33334/33335 plus the slot offset, a
      client connects one second after the launch to the host's address as it reached the pocket lobby
      (`session::join_game(plan, address)`; "relay-host" over the relay). The same connect wait (90 s), the same
      `launch_external`, the same return: `returned` leaves the game on the lobby it came from (the LAN page's
      `lan_protocol_live::leave_game`: a joiner's session ends, a host's leaving dissolves the game and shuts its
      pocket lobby down). `iced_ui::lobby_connect_status`/`lobby_game_returned` replace the `internet_*` names.
    - Saved games: the host's Game Type -> Saved Game opens the saved-game list (`won_dialogs`' file dialog over
      `Data\Saved Games\*.ees`, `LanDialog::SavedGames`); Load uploads the file (`LanSession::share_saved_game` ->
      `LobbyAction::ShareFile`, mode `saved_game`); every other player's service fetches it before the launch (the
      pocket lobby refuses the launch until all hold it); `DirectLaunch.file` carries it, `lobby_launch` writes it to
      `Data\Saved Games\` (not when the bytes are already there) and the plan's load type is 2 with the file as the
      map type. A cancel keeps the room's game type. (Since replaced by the shared picker and a saved game's seats:
      "Files" under Status.)
    - A Direct Connect row cannot know whether its game has a password: a join without one that the game refuses
      for its password now asks for it (`LanSession::password_needed`, `LanDialog::Password`, the WON password
      prompt's keys) and joins again; a wrong password is still the refusal's message.
    - The L4 notes: the WON lobby's own LAN discovery is off in lobby mode (`lanview::set_lan_discovery(false)`:
      `start_discovery` stops at once); leaving the LAN page for another lobby page while in a LAN game (not
      launching or playing) signs out of it (`lan_protocol_live::watch_page`: a host's leave dissolves); a bad typed
      address says `WONStatus.InvalidAddress` and the address.
    - Fixture: `lannet protocol lobby page <0/1> ingame hosting found direct staging ready chat file dialog launched`
      (tools/harness/README.md, "The LAN game gate"). `lan_game.py` runs on it by default (`--direct-join`: the joiner
      adds 127.0.0.1 on the Direct Connect tab; `--password-join`, `--chat-smoke`: a staging line each way,
      `--return-via-summary`); `--won` keeps the WON flow for `iced_compare.py --exercise won` (which now passes it),
      and `--lobby-only`, `--launch-holds`, `--browser-filters` require it. The main menu's MultiPlayer click (and
      every `fixture_game.click_widget`) now waits for two identical widget listings before the indexed `iclick`
      (a listing taken while the menu still laid out its widgets sent the click to Single Player), and
      `open_lobby` fails at once when another form opens.
    - Gates (Linux, xvfb): `lan_game.py` PASS (build/lan_game/20261217-040158-s0, -044719-s0), `--return-via-summary
      --chat-smoke` PASS (-041358-s0), `--return-via-summary` PASS (-044858-s0),
      `--direct-join --password-join` PASS (-043220-s0); `internet_game.py --with-game` PASS
      (build/internet_game/20261217-045214-s0). Flaky: two runs (-043443-s0 default, -043956-s0 --return-via-summary) failed with both
      ends' connect wait timing out (the client never answered over the LAN sockets), then passed again on the
      next two runs; the found address was 10.197.13.119 in the passing runs (the failing ones did not log it:
      the launch now says the address and why the connect wait ended). One run (-041037-s0) hit the MultiPlayer
      click race fixed above.
  - For L6: what is now unreachable with the default `lan.protocol: lobby` (reachable only with `won`, the
    `--won` harness and `iced_compare --exercise won`):
    - `ee_won_lobby`: the WON LAN lobby's channel and room (`lan.rs`, `lanobj.rs`, `lanlogic.rs`, `lanown.rs`,
      `staging.rs`, `stagingobj.rs`, `eegame.rs`/`eegamefn.rs`' host and join, `eexfer.rs` (8889 files),
      `lanview_files.rs`, `lanview_connect.rs`, the LAN parts of `lanview_create.rs`), `eeglue`'s
      `host_game`/`join_game`/`fill_game_options`/`load_saved_game`/`setup_saved_game`/`start_hosted_game` paths
      from a WON room, the WON connect dialog (`hold_connect_status`, `post_connect_status`'s channel), the fixture's
      `wonhold`/`wongametype` and the `lobby`/`wonchat`/`wondirect` lines' staging fields; `ee_won_net`'s LAN
      sockets, PingLogic and peer auth.
    - What the game still takes from them: `lanview` (the LAN page's tabs, Options with the LAN name, port and
      adapter dialogs, Help, `is_open`/`on_lan_screen`/`active_tab`/`player_name`/`lobby_options`/`help_state`,
      `GameKey`, `GameOptions`/`GameOption`, `StagingBrowser`, `WhisperTarget`, `CreateGame`), `lobbyrun`
      (`driving`, `dispatch`, `exit_with_status` via `eeglue::launch_external`: every lobby launch ends the WON run),
      `eeglue::EeWonEeGlueOp` (the ops `won_glue::internet::session` runs: `ServerNew`, `JoinConnect`, `HostRequest`,
      ...) and `gluesplit`, `lobbystrings` (every lobby text, `WONStatus.InvalidAddress`), `gameprv` (the screen
      type, the return from a game), `ee_won_net::ipaddr::local_addresses`, `ee_won_core::guistring`. The LAN page's
      service is polled only while the page shows (as the Internet's): a host's room is stale during its game.
- **L6. Delete WON**:
  - First move out what the rest of the game still takes from `ee_won_lobby`:
    - the lobby strings and resources (`lobbystrings`, `resource`, `eeresource`, `eesound`);
    - `server_filter`, `prefsobj`, `records`;
    - `lobbyrun` (the lobby's run and launch);
    - `gameprv`'s game return and message of the day;
    - `lanview`'s data types that the screens use;
    - `ipaddr::local_addresses`.
  - Then delete `ee_won_lobby`, `ee_won_net` and `ee_won_core`, the WON fixture commands (`wonhold`,
    `woninternet`, `wongametype`) and the WON core bootstrap in `won_glue.rs`.
  - Done (2026-12-17), in three commits: the switch and the WON paths out; the move; the deletion.
    `crates/ee_game/src/lobby` (replacing `won_glue`):
    - `shell.rs`: the lobby's run (open, the Internet and LAN pages, the LAN tab, the end of a run: leave or a
      launched game, the return from a game with its "game dissolved" message), its own dialogs (a message, the LAN
      name, port and adapter) and the show and hide around a game (was `lobbyrun`, `gameprv`, `lanview`,
      `eewindow`);
    - `prefs.rs`: the lobby's settings, now the `lobby_options` block of `config.yaml` (the LAN name and its saved
      names, port, adapter, Options' flags, the default tab, the connection speed, the server filters) in place of the
      WON lobby's own files (`prefsobj`); `adapters()` reads `ee_base::net_info`;
    - `filters.rs` (`server_filter`), `help.rs` (the Help pages, `httpdoc`'s local half), `plaintext.rs`,
      `strings.rs` (`lobbystrings`), `types.rs` (the data types the screens share, was in `lanview`, `records`,
      `gameprv`);
    - `launch.rs` (was `won_glue/internet.rs`): a lobby game's options and players into the game, its local
      address, and `session` (host, join, abandon, the hosted start) over the game's server, no WON op.
    The iced pages (`iced_ui/won/live.rs`, `lan.rs`, `lan_protocol_live.rs`) read the shell; the fixture's
    `wonstate` line comes from the shell and the protocol pages. `iced_ui/won/lobby_launch.rs` stays where it was.
    `tools/won_host_coverage.py` is gone (its enums went with the crates).
  - iced_compare: the WON-only milestones are no longer captured (host-connect-wait, joiner-connect-wait,
    host-dialog-file, host-dialog-confirm, host-dialog-add-friend, host-internet-lobby, host-internet-tou, and
    host-internet-create-account: the LAN gate has no lobby server, so its Internet page offers Retry, not Create
    Account); the ratchet waits for the owner's approval.
  - Left: the `won` names in the iced modules (`iced_ui/won*`, the `won_*` widget keys, the fixture's `wonstate`
    line) and the game seams' `won_*` calls (`screens/es_direct.rs`); the adapter choice is saved but a session
    still binds adapter 0, and `lobby_options.default_tab` does not pick the first page (both as before); the
    `won_glue` shim in `lib.rs` for `rts/graphics.rs` (renderer glue, owned elsewhere).
  - The won names, done (2026-12-17), in two commits: `iced_ui/won/` is `iced_ui/lobby_screens/` (the lobby's kit,
    pump and live hosts; `crate::lobby` stays the shell), `won_internet`, `won_staging` and `won_dialogs` are
    `lobby_internet`, `lobby_staging` and `lobby_dialogs`, the `Won*` types `Lobby*`, the seams `lobby_net`,
    `lobby_info_*`, `lobby_rejoin_room`, the goldens `lobby_*`; the widget keys are `lobby_*` and the fixture's lines
    `lobbyview` and `lobbytext` (`iced_compare.py` still parses an old capture's `wonstate`). Kept: the
    `iced_compare --exercise won` name and its milestone ids (the frozen references are filed under them; a rename
    is a removal for the ratchet), the original's record and control names (`gWonNet`, `mWonNetPassword`, the
    `EEUICWonNet*` boxes), the lobby's data (`Data/WONLobby Resources`, `WONStatus.*`), the retired `ui_iced.won_*`
    config keys the settings ignore, and the `won_glue` shim.
  - Default Tab, removed (2026-12-17, owner's request): the Options tab's Default Tab combo (`lan_opt_default_tab`)
    and its `lobby_options.default_tab` value went (nothing read it: the LAN page always opens on its LAN tab); an
    old `config.yaml`'s value is ignored and Restore Defaults clears it. The `lan_lobby_options` golden changed;
    the `won/host-lobby-options` frozen B needs a refreeze (owner's approval).
  - The network adapter choice, removed (2026-12-17, owner's request): the Options tab's Choose Network Adapter...
    (`lan_opt_adapter`), its dialog (`LobbyDialog::ChooseNetworkAdapter`, the shell's `Dialog::ChooseAdapter`), the
    saved `lobby_options.network_adapter` and the test profile's `EE_TEST_FAKE_ADAPTER` went: a session always
    binds adapter 0 (`launch.rs`'s `default_adapter`), so the choice only changed the Options tab's shown address
    and the default LAN name, now this machine's first non-loopback address. An old `config.yaml`'s value is
    ignored and Restore Defaults clears it. The game's own `mNetworkAdapter` record stays. The
    `won/host-dialog-adapter` milestone and its references go with the dialog (owner's approval).
  - **Pending on Windows: refreeze the Options tab's captures** (approved by the owner 2026-12-17). Both removals
    change the Options tab, so frozen B of `won/host-lobby-options`, and of `won/host-dialog-lan-name` and
    `won/host-dialog-lan-port` if they drift (the tab shows behind those dialogs), must be re-frozen. The `won`
    reference exercise does not run on Linux (the fixture rejects its load hold), so it was not done here. On
    Windows: `python -I tools/iced_compare.py --reference --exercise won`; for the milestones that fail only on
    the Options tab's change, `--freeze --rebaseline-b <milestone>` from that run's B and blank-glyph B; commit the
    new files with `Owner-approved: re-freezing won/host-lobby-options[, ...] (the Options tab lost its unused
    Default Tab and network adapter settings; approved 2026-12-17)` and the old and new PNGs in its merge notes.

The order is L1 and L3 in parallel, then L2, then L4 and L5, then L6 (which can be split by crate). Each phase
leaves the game working: LAN stays on WON until L5 switches it over.

## Risks

- **Saved-game paths**: today a joiner's file lands in `data\Saved Games\`, checked by size and checksum. The pocket
  lobby's files are by SHA-256; map them back to a saved game by name on the joiner.
- **Liveness**: today it comes from silence timeouts (300 s host, 120 s joiner pings). The SSE stream's heartbeat
  and the host's session end replace them.
- **Mixed versions**: a new game cannot see an old one's LAN games, and that is accepted (no compatibility goals).
- **The harness**: `lan_game.py` (1,043 lines) parses WON fixture lines. Port it in L5, not before, so the gate
  keeps running through L1-L4.
