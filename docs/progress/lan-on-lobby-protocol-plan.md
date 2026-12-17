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
| Game traffic | the relay | direct sockets (33334/33335), as today |
| Files | `/v1/files` on the server | `/v1/files` on the pocket lobby (replaces 8889) |

Why this design rather than a new peer protocol: it keeps one staging model, one client, one set of screens and one
set of tests. The staging rules are already in memory and free of the database (`ee_lobby_server/src/games/store.rs`).

## The owner's decisions (2026-12-17: all five accepted)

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
