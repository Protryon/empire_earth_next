# The lobby protocol: one HTTPS service in place of WON

A plan for MODERNIZATION_PLAN H5 ("our own servers in place of WON's", the "modernized protocol" the iced plan's
Internet screens wait for). Draft, 2026-12-07. The API is specified in [../lobby/openapi.yaml](../lobby/openapi.yaml).

## Status

- **P0 done (2026-12-09, branch `lobby-p0`).** The crate `crates/ee_lobby_api` (no game crate, no networking, no
  `unsafe`: `unsafe_code = "forbid"` in its `[lints]`):
  - `account`, `info`, `lobby`, `game`, `event`, `problem`: the serde types of every operation, camelCase on the wire;
    `Id` and `Sha256` are validated newtypes; request bodies implement `Validate` (the spec's lengths, ranges and
    patterns, `validate::limits` and `validate::patterns`); passwords and tokens print as `***` in `Debug`.
  - `SignIn` (tagged by `grant`) and `Event` (tagged by `type`, `Event::name` is the SSE `event` field) are serde
    internally tagged enums of named structs; `patch` has RFC 7396 merge patch and the nullable patch field.
  - `relay`: the frame codec (`[u8 channel][u16 peer, big-endian][payload]`, payload at most 64 KiB), channels
    game/transfer/control, and the JSON control messages `peerJoined`/`peerLeft`/`keepAlive` (the frame's peer is the
    peer the message is about).
  - `config`: the `lobby` block of `config.yaml` (`server`, `allow_insecure_loopback`, `ca_file`) with its defaults
    (the play Worker for new installs, LAN only for an explicit empty server) and checks: https only; http only to 127.0.0.0/8 or ::1 and only when allowed (a name such as
    `localhost` is not trusted); no credentials, query or fragment. Not yet wired into the game's settings store (P2).
  - `openapi`: the document derived with utoipa 6; `tests/openapi_spec.rs` compares it with `docs/lobby/openapi.yaml`
    as values and lists every difference; `tests/constraints.rs` keeps the schema's literal limits equal to the code's;
    `cargo run -q -p ee_lobby_api --example openapi` prints the derived document.
- **What changed in the spec** (to match good Rust types; the intent is kept):
  - OpenAPI 3.2.0 (the draft already used 3.2's `itemSchema` for the event stream); `info.summary` folded into the
    description (utoipa has no `summary` there).
  - Path parameters are per operation; `components/parameters` is gone.
  - Inline schemas became named components: `ProblemCode`, `NewsItem`, `ReportReason`, `ChatScope`, `GameMode`,
    `RemovalReason`, `SessionEndReason`, `SetReady` (the ready body), `GameChatText` (was `allOf` `ChatText` +
    `teamOnly`), `SignIn` (the session body), `Sha256` (also `GameSettings.file`), and `RelayControl` (new, the
    control messages). `PasswordOnly` is `JoinRoom`.
  - `Event` is a `oneOf` of named variant schemas (`ChatEvent` ... `SessionEndedEvent`) with a discriminator mapping,
    as `SignIn` is for `PasswordGrant`/`RefreshGrant`; single-value `enum` in place of `const` (the tags, the
    `Upgrade` header).
  - `Launch.hostPeer` (always 0) is gone: `peer` 0 is the host (`relay::HOST_PEER`).
  - Integers carry their format (`int32`, `int64` for `revision`) and `minimum: 0`; `Problem.status` is 400..599;
    `Slot.index` is 0..15 like the slot path parameter; emails have `maxLength: 254`; `flags` has `propertyNames`;
    `joinRoom`'s optional body is `JoinRoom` or null.
  - Every schema has a description; the relay's description gives the payload limit and the control messages.
- **P1 in progress (2026-12-16, branch `won-next`).** `crates/ee_lobby_server` (core: config, problem-detail
  errors, access tokens, the event hub, a test harness) and `crates/ee_lobby_client` (the client and the relay
  connection, kept free of game crates: `ee_net` wraps it for the UI). Areas: accounts, social, games, relay.
- **P3 in progress (2026-12-16, branch `lobby-k`).** The Internet screens keep their models and views; only what
  they talk to changes. In `crates/ee_game/src/iced_ui/won/`:
  - `backend.rs`, the seam: `LobbyBackend` (`state() -> &LobbyState`, `send(LobbyAction)`, `poll() -> Vec<LobbyNotice>`,
    the shape of `ee_net::lobby::LobbyService`), `LobbyState` in `ee_lobby_api` types (connection, server info with
    terms and `email_reset`, account, rooms, the current room and its members, chat with whispers, friends with
    presence, ignored, games, staging and its chat, the local identity), `FakeBackend` for tests, `NoService`.
  - `protocol.rs`: `ProtocolLobby` maps the state onto the `won_internet`, `won_dialogs` and `won_staging`
    snapshots and their actions onto `LobbyAction`s (login; create account with the service's rules, email required,
    no birth date, then the terms; rooms with passwords; chat, whispers, friends, ignore; the game list with the
    relay round trip as the ping and the identity check; Create Game; staging slots, teams, colours, settings,
    ready, kick, chat, launch). `problem.rs`: every `ProblemCode`'s message (the lobby's strings where one fits,
    else the port's English and German).
  - The lobby's Internet page shows only these screens (`protocol_live.rs`; `install_backend` takes the service;
    without one they show no server). WON's Internet stack is no longer reached from the menu. Left: lane J's
    service behind the seam,
    the launch over the relay (`take_launches`), password reset by email, a harness run with a server.
- **Gaps closed (2026-12-17, branch `lobby-p`):**
  - `lobby.ca_file` reaches the relay: `RelayOptions::for_settings` trusts the file's certificates besides the webpki
    roots (as the REST client does), and `relay_host::install` uses the game's settings when given no TLS config.
  - `/clear` at the chat log's 500-line cap: the screens' chat lines carry their number in the service's log
    (`LobbyState::chat_dropped`), so a clear stays a clear of the lines before it while the log drops its oldest.
  - The OpenAPI document lists every status each handler answers (checked handler by handler); the statuses any
    request can get (429 at the per-address ceiling, 413 over the body limit, 401 without a token) are in its
    description.
  - `lan_game.py --internet-smoke` (WON's simulated Internet lobby) is removed; `internet_game.py` is the Internet
    lobby's harness.
- **P4/P5 gaps closed (2026-12-17, branch `lobby-q`).**
  - **Back to the lobby after a game.** `internet_launch::returned` (now `lobby_launch::returned`, on `EELobbyReturnFromGame`): the game's network
    objects deleted, `tokio_host::end_chosen_host` (the relay plug-in gives way to a `TokioHost`, the relay closes),
    and the player leaves the launched game on the service (the host's leaving ends it for everyone). Found on the
    way: the host's server forgets every client's seat when the host's own connection request arrives, and over the
    relay a client could connect before it, so the joiner was dropped at the start (an observer who could not
    leave); `relay_host::install` now holds the host's client frames until `HeldPeers::admit` (after the
    host's request). And a client leaving crashed (`free(): invalid pointer`): `set_player_name` wrote a player's
    `WideText` name as a `UWideString` handle (fixed: written as the `WideText` it is). And the host's staging room
    stayed open after its leave: the staging the server sent when the joiner left was queued while the game ran
    and applied after the leave; `LobbyState` now drops a staging for the game it last left until the player hosts
    or joins it again.
  - **Carried into the game:** observers (an observer slot's player is game player type 2 from player 8, seated and
    awaited by name as a human). **Not carried** (the game has nowhere to put them, `won_glue/internet.rs` header):
    a computer slot's own difficulty (one `Difficulty` option) and civilizations (no civilization in a game player
    record; the game's own start-up choice stands, as on the LAN).
  - **Files:** `LobbyAction::ShareFile` (the host uploads a scenario or saved game and names it in the settings),
    the service fetches the file its game names by itself (`LobbyState::file_needed`, hash-checked; the server counts
    it as `hasFiles`), the launch writes it to `Data\Scenarios\` or `Data\Saved Games\` and starts with load type 1/2,
    the file's name as the map type and each player's loaded type (as the LAN's `fill_game_options`). A settings
    patch from the staging screen keeps the room's file (the patch always carries `file`/`fileName`; null cleared
    it). **Left:** the staging screen has no file picker on the Internet page yet (the LAN's goes through its own
    file dialog), so nothing sends `ShareFile` from the UI; a multiplayer saved game's seats (the LAN's
    `EELobbyLoadSavedGame` reserved slots) are not mapped; joining as an observer is not offered by the screens.
  - The gate (`internet_game.py --with-game`) now also leaves the game on both ends (`game-return`: back in the
    lobby, signed in, in the room, out of staging, nobody in the room shown in a game) and plays a second game
    (`game-again`); it fails when a player starts as an observer. Passed on Linux (xvfb, 60 s of play) on
    2026-12-17.

## Goal

Internet play through one central service, reached only over HTTPS:
- **Everything over HTTPS.** Accounts, the lobby (rooms, chat, presence, friends), the game list, staging, file
  transfer, and the game's own lockstep traffic, which goes through the server's relay over a WebSocket on the same
  HTTPS origin (`wss://`). No other ports, no port forwarding, no NAT traversal: a player behind any NAT or proxy that
  allows HTTPS can play.
- **Configurable.** The server's URL is a setting (`config.yaml` `lobby.server`), so anyone can run their own; the
  server is open source in this repository and runs as one binary (or one container).
- **LAN play is unchanged.** The LAN lobby (UDP discovery, the TCP lockstep on 33334/33335) stays as it is; this plan
  only replaces the Internet path.

## Where things are

- The WON Internet stack (`ee_won_net`: routing, directory, auth, GameSpy, the HTTP client now on reqwest + rustls;
  `ee_won_lobby`'s Internet screens and logic) talks to servers that no longer exist. It is being deleted (the owner's
  decision, 2026-12-16, reversing "port, not delete"): the WON Internet stack goes, the pieces LAN and direct-IP play
  use stay (docs/progress/won-internet-removal.md).
- Networking is on tokio (C2 done): one runtime in `ee_net`, `reqwest` with `rustls` (`ring`), transport timeouts on
  real time, pacing on the game clock, inputs reach the sim through an ordered channel at tick boundaries.
- The lockstep transport (`ee_net` client/server, the `ee_net_tcp` plug-in) is peer-hosted: the host runs the
  lockstep server, the others connect to it over TCP. A whole tick's inputs are ordered by the server (arrival order;
  C2's open question on (player, sequence) order still stands).
- The iced Internet screens (`won_internet`, `won_dialogs`, `won_staging`) exist behind switches, wired to the WON
  logic; their parity with the original screens is still open (iced-followup.md). Their look stays the original's
  (owner rule); only what they talk to changes.
- Identity checks: the lobby compares a commit and a data sum (MODERNIZATION_PLAN G7/G8).

## Design

### Shape of the API

- **REST over HTTPS** for every action (`POST`/`PUT`/`DELETE`, JSON). Versioned paths (`/v1/...`).
- **Server-sent events** (`GET /v1/events`, `text/event-stream`) for everything pushed: chat lines, presence, room
  and game-list changes, the staging room's state, invites, the launch. One stream per signed-in client, resumable
  with `Last-Event-ID`. SSE is plain HTTPS, works through proxies, and reqwest reads it as a body stream.
- **The relay** (`GET /v1/games/{gameId}/relay`, upgraded to a WebSocket): carries the lockstep traffic during a
  game (below). OpenAPI cannot describe the frames; the spec documents the endpoint and the frame format is defined
  in this plan and in the shared types crate.
- **Errors**: RFC 9457 problem details (`application/problem+json`) with a stable `code` the client maps to the
  screens' messages (translated through the lobby string tables).
- **Spec and code stay one**: the request and response types live in a shared crate (`ee_lobby_api`, serde types),
  the crate derives the OpenAPI document from them (`utoipa`), and a test fails when the committed
  `docs/lobby/openapi.yaml` differs from the derived one.

### Accounts and sessions

- Username + password accounts (argon2id on the server), optional email (only for password reset), a terms-of-use
  acceptance the server records. No CD keys (no retail compatibility).
- `POST /v1/session` returns a short-lived access token (bearer, ~15 min) and a refresh token (rotating, ~30 days,
  stored in the user's profile folder; "remember password" stores only the refresh token, never the password).
- Guest play is optional on servers advertising `guestLogin` (see the updated decision below).

### The lobby

- **Rooms**: listed, joined, created (optional password), left. A room has members and a chat. Presence (online, in
  room, in staging, in game) is pushed as events.
- **Chat**: room chat, whispers, friends, ignore (client- and server-side), server announcements. Length and rate
  limits on the server.
- **Server info**: MOTD, news, terms of use, the minimum client version, the server's name.

### Games: list, staging, launch

- A game is created by its host with its name, an optional password, the settings the staging room shows (map type
  and size, epochs, resources, variant, difficulty, speed, unit limit, wonders, flags), and its identity (build
  commit, data sum, mod set when H7 lands).
- **The game list** (`GET /v1/games`, filtered by status, room, text; updates pushed as events) shows name, players,
  skill, status and the relay round trip (the "ping" column: measured to the server, which is where the traffic goes).
- **Joining** checks the password and the identity (build and data must match the host's; the server refuses with a
  problem code the screen explains). Kick and ban are the host's.
- **Staging** is server-held state: slots (human, computer with difficulty, closed, open, observer), teams, colours,
  ready flags, settings, chat. Every change is a `PATCH`/`POST` from the client allowed to make it (the host for
  settings and other slots, each player for their own slot), and the new state is pushed to everyone in the game.
- **Files** (scenarios, saved games): content-addressed by SHA-256. The host uploads (`PUT /v1/files/{sha256}`), the
  joiners download (`GET`) what they lack; the staging room shows the transfer state. Size limits per file.
- **Launch**: the host starts; the server checks that everyone is ready, moves the game to `in_progress`, and sends
  each player a `launch` event with a relay ticket.

### The relay (the game's traffic over HTTPS)

- Each player opens `wss://<server>/v1/games/{gameId}/relay` with its ticket. The server is a **tunnel, not a game
  host**: it carries the existing `ee_net` lockstep byte streams unchanged between the host's lockstep server and each
  client, so the lockstep protocol, its ordering and its determinism do not change.
- Frames: binary WebSocket messages, `[u8 channel][u16 peer][payload]`; channel 0 game (the lockstep's UDP datagrams
  on 33334, one per frame: the relay keeps frame boundaries and order), 1 transfer (it carried the
  engine's file transfer; the game has none since December 2026 and drops what comes on it), 2 control (peer joined/left, keep-alive). The host's relay connection carries every peer's
  streams multiplexed by `peer`; a client's carries only its own.
- On the client, the relay is a new implementation of `ee_net_tcp`'s `Host` trait (the seam C2.2 created),
  `ee_net::net::relay_host::RelayHost`: the plug-in and the lockstep code above it see sockets as before (virtual
  addresses 10.88.x.y per peer). The host's lockstep server accepts relay peers as if they were LAN peers.
- Latency: one extra hop through the server. The tick interval and the lag tuning (`tune.rs`) already absorb
  Internet latency; measure in the gate below. A direct peer path (host reachable) can be added later as an option;
  it is not part of "everything over HTTPS".
- Later (H4, H6): rejoin a running game, or the server hosting the lockstep itself (EE-SIM as host) — the relay is the
  place they plug in.

### Configuration (`config.yaml`)

```yaml
lobby:
  server: https://play.eenext.workers.dev/ # default when omitted, empty string for LAN only
  allow_insecure_loopback: false        # http:// only for 127.0.0.1/::1 (tests, local servers)
  ca_file: ""                           # an extra CA (a self-hosted server with a private CA)
```

TLS is always on except for loopback when allowed. The client sends a `User-Agent` with the game's version and
nothing that identifies the player beyond the account.

### The server (`crates/ee_lobby_server`, one binary)

- Rust, `axum` on tokio, the same `ee_lobby_api` types. Storage: PostgreSQL (sqlx; the owner's decision,
  2026-12-16: no SQLite). Tests run on a database per test (`tools/lobby_test_db.sh start` runs one in Docker,
  `EE_LOBBY_TEST_DATABASE_URL`; without it the database tests are skipped, `EE_LOBBY_REQUIRE_DB=1` fails them).
- In-memory state for rooms, presence, staging and the relay; durable state for accounts, bans, files' metadata.
- Rate limits per account and per address; size limits on every body; problem codes for every refusal.
- Ops: a health endpoint, structured logs (`tracing`), metrics (Prometheus text), a container image, a sample
  reverse-proxy config. TLS terminated by the server (rustls) or by a reverse proxy.

## Phases

Each phase is its own merge, with tests; nothing changes LAN play.

1. **P0, the contract** (done, see Status). `ee_lobby_api` (types, problem codes, event and relay frame types), the
   derived OpenAPI checked against `docs/lobby/openapi.yaml`, the configuration keys. Review the spec with the owner
   before P1.
2. **P1, the server, lobby part.** Accounts, sessions, server info, rooms, chat, presence, friends/ignore, the event
   stream, the game list. Integration tests in-process (axum + a test client).
3. **P2, the client.** `ee_net::lobby`: an async client on the existing runtime (reqwest + rustls), the event stream
   with resume, token refresh, a typed lobby model the UI reads, delivered to the UI thread through a channel. Tests
   against the in-process server.
4. **P3, the screens.** The iced Internet screens on the new client (login, create account, terms, rooms, chat, game
   list, host and join), keeping the original screens' look (the parity gate applies). The WON Internet path is no
   longer reached from the menus, and its code is deleted (the owner's decision, 2026-12-16).
5. **P4, staging and files.** Server-held staging, the iced staging screen on it, content-addressed files.
6. **P5, the relay and the launch.** The relay endpoint, the relay `Host` implementation, launch tickets; the first
   Internet game end to end.
7. **P6, hardening.** Identity checks (G7/G8, and the mod set with H7), rate limits, moderation (reports, bans),
   reconnect of the event stream and the relay within a game's timeout, the server's ops pieces.
8. **P7, a deployment.** Owner's call: who runs the default server, under which domain.

## Gates

- Unit and integration tests for every endpoint (the server in-process) and for the client against it.
- A spec check: the derived OpenAPI equals the committed one.
- **An Internet game gate** (`tools/harness/internet_game.py`, like `lan_game.py`): starts a local server on
  loopback (`allow_insecure_loopback`, or a test CA), two game instances sign in, chat, the host creates a game, the
  joiner finds and joins it, both ready, the host launches, 60 s of play through the relay. It joins `gates.sh` once
  P5 lands.
  - **Runs now (2026-12-16, branch `lobby-l`), without the game:** `tools/lobby_server.py` (a fresh database, the
    server on a per-slot loopback port) and two `ee-lobby-bot`s (`crates/ee_lobby_bot`): sign-up, room chat, host,
    join, ready, launch, and a byte exchange through the relay on both streams, checked byte for byte.
  - **After wiring** (`--with-game`, off by default): the game stages drive two instances through the fixture;
    they need the Internet screens on the new client (P3/P4), the relay adapter (P5) and the fixture's `lobbynet`
    line and widget keys listed in tools/harness/README.md "The Internet game gate".
- `sim_bench` and the oracle unchanged (the relay is a transport: the sim must not see it).
- macOS and Linux runs of the gate (the client is cross-platform; cross-platform play itself needs MODERNIZATION_PLAN
  G10 first).

## Don't

- Don't change the lockstep protocol or the sim for this: the relay carries the existing streams.
- Don't put networking in `ee_sim`.
- Don't send anything that identifies the player except the account; don't log passwords or tokens.
- Don't break LAN or direct-IP play while the WON Internet code is deleted: they keep their own path.
- Don't change the Internet screens' look: they keep the original's (iced parity rule).

## The owner's decisions (2026-12-16)

1. **Guest play** (updated 2026-12-26). Keep guest sign-in on the hosted lobby. Desktop and browser
   clients offer **Play as Guest** when `GET /v1/info` advertises `guestLogin`. A guest has a temporary,
   visibly marked nickname and no refresh token. The standalone server remains account-only.
2. **Default deployment** (updated 2026-12-25). New installations use `https://play.eenext.workers.dev/`
   for `lobby.server`. Existing URLs and explicit empty strings (LAN only) are preserved.
3. **Email is required** on every account. SMTP is optional in the server: with it, the server verifies addresses
   and sends password resets; without it, addresses are stored unverified and an admin resets passwords with the
   server's command line.
4. **Skill stays self-reported** (the original's column). No ladder.
5. **Everything through the relay**; the ping column is the round trip to the relay. Direct play stays where it is
   needed: LAN and direct-IP games keep their own path, and a direct mode may come back to the Internet lobby later.
6. **Lockstep input order: the host's arrival order**, for now (C2's question stays open).
7. **Data retention:** chat is never stored; accounts are kept until their owner deletes them (a delete endpoint
   joins the spec); reports are purged after 90 days; files 30 days after their last use.
8. **TLS at a reverse proxy**, most likely Cloudflare in front. So: the client address comes from
   `CF-Connecting-IP` only when the server is told it is behind a trusted proxy; the event stream and the relay keep
   their keep-alives well under Cloudflare's 100-second idle timeout; file uploads stay under its body limit (100 MB
   on the free plan); the event stream is sent unbuffered (`Cache-Control: no-cache`).
9. **One server process.** Rooms, staging and the relay stay in memory.
10. **The WON Internet stack is deleted**, not kept as a reference (reversing the earlier "port, not delete"). LAN and
    direct-IP play keep the WON pieces they use; the new screens are the only Internet path.
