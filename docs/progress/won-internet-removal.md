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

## Left

1. Auth and login, CD keys and certificates (`authcpp`, `authctx`, `authflow`, `authlogin`, `authobj`, `cdkey`,
   `cdkeystore`, `cert`, `certhost`, `getcert`, `reqhost`, `server`, `servctx`) and `lobbyprv`'s server and auth
   construct ops: the LAN host's peer authentication on a join reaches them. They go with the peer authentication.
2. Keep the peer authentication only if the LAN join still needs it; else `peerauth`/`peerobj`/`peerop`/`hostauth`
   and the crypto (`auth`, `elgamal`, `bigint`, `der`, `blowfish`) can go too.
3. The calls kept only for their numbers (`EeWonPersistCall`'s friends, last room and reconnect id,
   `EeWonStagingCall::HostGame`/`HandleKicked`): drop them when their goldens are regenerated.
4. The old Internet view modules in `ee_game/src/iced_ui/won_internet` (`quick_play`, `documents`, `credits`,
   `options`, `usernames`) and the admin, bad-user and account panels of `won_internet.rs`: they are woven through
   `won_internet.rs`'s texts, snapshot, messages and actions (and their tests), not just `won/protocol.rs`'s
   no-op arms, so they go with the Internet screen's rework.
