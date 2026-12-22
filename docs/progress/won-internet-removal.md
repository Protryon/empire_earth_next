# Removing the WON Internet stack

The owner's decision (2026-12-16): the old WON Internet play goes; LAN play and direct-IP games stay. Internet play
moves to the HTTPS lobby (`crates/ee_lobby_*`, docs/progress/lobby-protocol-plan.md). This is the map of the WON
crates by who reaches them, and what has been removed so far. The compiler is the source of truth: delete, build,
follow the errors.

## Who reaches what

There is no C++ left: every `ffi*`/`extern "C"` name is a Rust call or dead.

(a) **The LAN lobby** (`ee_won_lobby`: `lan`, `lanlogic`, `lanobj`, `lanown`, `lanview*` minus its Internet
functions, `staging`, `stagingobj`, `lobbyops`, `lobbyhost`, `persistobj` (saved LAN names, direct-connect list,
options), `chatobj`, `model*`, `eegame`, `eexfer`, `eeglue`, `gluesplit`, `gameprv`, `logicshell`, `logics`'s
PingLogic). From `ee_won_net`: the socket layer (`socket`, `sockobj`, `sockop`, `sockops`, `qsock`, `udpmgr`,
`udpops`, `ipaddr`, `ipobj`, `asyncop`, `opobj`, `thread`, `sockthread`, `apicore`, `runtime`), the buffers and
texts (`buffer`, `wire`, `text`, `chat`, `plaintext`, `strcase`, `parser`), the core tables (`cppcore`, `cppnet`,
`netmade`, `virt`, `objreg`, `rc`, `rckind`), `dnstest` (the direct-connect address lookup), the peer
authentication the LAN host runs on a join (`peerauth`, `peerobj`, `peerop`, `hostauth`, hence `auth`, `elgamal`,
`bigint`, `der`, `blowfish`, `md5`, `random`), the lobby config (`cfgobject`, `cfgparser`, `cfgval`, `config`,
`configobj`, `titleobj`, `titlecfg`, `regkey`) and the files (`file`, `wonfile`, `cfile`, `path`, `crc16`).

(b) **Direct-IP games** (`ee_game` `screens/es_direct.rs`, `str_direct.rs`, `gamecpp/server_direct.rs`,
`won_glue.rs`): only `eeglue` (`local_address`, `post_connect_status`), `records::EeWonNetInfoFields`,
`gameprv::set_message_of_the_day` and, through `won_glue`, the core hooks (`cppcore::EeWonCoreHooks`, `netmade`,
`virt`, `buffer`, `opobj`) and `apicore`/`sockthread`/`runtime`. The game's own direct connection is
`ee_net`, not WON.

(c) **`ee_game` outside the Internet screens and `ee_won_core`**: `lobbystrings`, `lobbyrun`, `eesound`,
`eeresource`, `resource`, `server_filter`, `prefsobj`, `modelobj`; `ee_won_core` uses `ee_won_net`'s texts only.

(d) **Internet only**: in `ee_won_lobby`, RoutingLogic (`routelogic`, `routing`, `dlgsplit`), the directory read
(`dirread`), InitLogic and AccountLogic (in `logics`, `netlogicops`, `gamelogic`'s init/account hosts,
`account_data`, `flow`'s TOU), the Internet halves of `lanview` and `lanview/account`; in `ee_won_net`, auth and
login (`authcpp`, `authctx`, `authflow`, `authlogin`, `authobj`, `cdkey`, `cdkeystore`, `cert`, `certhost`,
`getcert`, `regkey`'s CD key use), the directory (`dir`, `dirlist`, `dirops`, `reqdir`), the request servers
(`admin`, `adminop`, `db`, `reqop`, `reqops`, `reqhost`, `reqlast`, `reqmake`, `patch`, `verop`, `miscops`, `ftp`),
routing (`routeconn`, `routecpp`, `routemsg`, `routeop`, `smartroute`, `servconn`, `server`, `servctx`,
`userstatus`), the firewall test (`fwhost`, `fwop`), the documents (`httpdoc`, `httpget`) and GameSpy.

## Removed

- `ee_won_net`: GameSpy, the FTP and file-push host ops, MultiPing, registry auth, the directory change op, the
  routing request shims, the debug and perf-timer leaves (no caller). Then the Internet half: routing
  (`routeconn`, `routecpp`, `routemsg`, `routeop`, `smartroute`, `servconn`, `userstatus`, `rustref`), the
  directory (`dir`, `dirlist`, `dirops`, `reqdir`), the request servers' ops (`admin`, `adminop`, `db`, `reqops`,
  `reqlast`, `reqmake`, `patch`, `verop`, `miscops`; `reqop` keeps only `Checked` and `hex`), the firewall test
  (`fwhost`, `fwop`), the documents and HTTP (`httpdoc`, `httpget`, `ftp`, the web proxy file), with their
  `cppcore`/`cppnet`/`netmade`/`virt`/`hostcore` arms and the core hooks `new_route_op`, `route_virtual` and
  `new_http_conn` (`won_glue`). The numbered host codes, core objects and rc kinds keep their numbers (the
  removed ones leave gaps).
  Goldens gone with their ops: `adminop`, `fwop`, `miscops`, `reqdir`, `reqlast`, `reqops`, `verop`, `routeops`,
  `servconn`, `smartroute`, `hostop`.
- `ee_won_lobby`: RoutingLogic (`routelogic`, `routing`, `dlgsplit`) and the directory read (`dirread`), with every
  dispatcher arm that served them (`modelobj`, `persistobj`, `netops`, `netlogicops`, `lobbytext`, `logicshell`,
  `gamelogic`). InitLogic and AccountLogic (`logics` keeps PingLogic; `account_data`, `gamelogic`'s init and
  account hosts, `flow`'s TOU), and `lanview/account` down to the profile and help checks the Internet screens
  still read. The lobby's start is `Open` (saved settings, network adapter, UDP port, music); the network adapter
  dialog calls `lanview::ask_adapter()`. `lobbyprv`'s logics are Dialog, Staging, Lan and Ping (`golden_logics.txt`
  filtered to PingLogic's calls).
- `ee_game`: the old Internet paths of the iced lobby screens and `lanview`'s Internet shims.
- The calls kept only for their numbers: `EeWonPersistCall`'s users, friends, last room and reconnect id (the
  user file still loads and saves its friends and reconnect id; `FindFriend` stays for `modelobj`), and
  `EeWonStagingCall::HostGame`/`HandleKicked` (the staging golden's replay calls `host_game`/`handle_kicked`
  directly; the recorded file is unchanged).
- The old Internet views: `ee_game/src/iced_ui/won_internet`'s `quick_play`, `documents`, `credits`, `options` and
  `usernames`, and `won_internet.rs`'s help, credits, settings, browser, saved-names, lost-password/username,
  moderator, admin and bad-user panels, with their texts, snapshot fields, messages, actions and tests. The
  Internet screen itself stays (the lobby service controller drives it through `won/protocol.rs`): the root chrome
  has four tabs, the Internet chrome Lobby and Game. In `ee_won_lobby`: `lanview`'s Internet view types (games,
  rooms, players, moderation, chat, options, documents, restrictions), the credits (`CreditsDialog.cfg`'s parser,
  `LobbyDialogKind::Credits`), `lanview/account` and `is_valid_email`. Pixel goldens gone: `won_internet_credits`,
  `_help`, `_news`, `_quick_play_800x600`, `_quick_play_expert`, `won_login_help`, `_lost_password`,
  `_lost_username`; the iced_compare milestone `won/host-internet-credits` and its references (the ratchet test
  wants an `Owner-approved:` line for that); `lan_game.py --internet-smoke` (already broken).

Counts (`.rs` lines, `unsafe {` blocks) at 3d88bf652b -> after this step: `ee_won_net` 44,746 / 901 -> 44,746 /
901 (what is left there is Left 1-2); `ee_won_lobby` 36,717 / 294 -> 36,049 / 288; `ee_game/src/iced_ui` 84,950
-> 82,736 lines.

## Left

All of it went with the crates (2026-12-17, docs/progress/lan-on-lobby-protocol-plan.md L6): the list below is the
state before that.

1. Auth and login, CD keys and certificates (`authcpp`, `authctx`, `authflow`, `authlogin`, `authobj`, `cdkey`,
   `cdkeystore`, `cert`, `certhost`, `getcert`, `reqhost`, `server`, `servctx`) and `lobbyprv`'s server and auth
   construct ops: the LAN host's peer authentication on a join reaches them. They go with the peer authentication.
2. Keep the peer authentication only if the LAN join still needs it; else `peerauth`/`peerobj`/`peerop`/`hostauth`
   and the crypto (`auth`, `elgamal`, `bigint`, `der`, `blowfish`) can go too.
3. What the trimmed Internet screen still carries: `LobbyDialogKind::TermsOfUse` (the Create Account terms),
   `staging_tab`/`ReturnToGame`, `AccountRules::Won`, `won_staging`'s Internet tabs, the routing prompts and init
   warning, and `ChatCommand`/`Preset`/`Inspect` (no-ops in `won/protocol.rs`). They go with the screen when the
   HTTPS lobby replaces it.
