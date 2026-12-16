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
`netmade`, `virt`, `objreg`, `rc`, `rckind`, `rustref`), `dnstest` (the direct-connect address lookup), the peer
authentication the LAN host runs on a join (`peerauth`, `peerobj`, `peerop`, `hostauth`, hence `auth`, `elgamal`,
`bigint`, `der`, `blowfish`, `md5`, `random`), the lobby config (`cfgobject`, `cfgparser`, `cfgval`, `config`,
`configobj`, `titleobj`, `titlecfg`, `regkey`) and the files (`file`, `wonfile`, `cfile`, `path`, `crc16`).

(b) **Direct-IP games** (`ee_game` `screens/es_direct.rs`, `str_direct.rs`, `gamecpp/server_direct.rs`,
`won_glue.rs`): only `eeglue` (`local_address`, `post_connect_status`), `records::EeWonNetInfoFields`,
`gameprv::set_message_of_the_day` and, through `won_glue`, the core hooks (`cppcore::EeWonCoreHooks`, `netmade`,
`virt`, `buffer`, `opobj`, `rustref`) and `apicore`/`sockthread`/`runtime`. The game's own direct connection is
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
  routing request shims, the debug and perf-timer leaves (no caller).
- `ee_won_lobby`: RoutingLogic (`routelogic`, `routing`, `dlgsplit`) and the directory read (`dirread`), with every
  dispatcher arm that served them (`modelobj`, `persistobj`, `netops`, `netlogicops`, `lobbytext`, `logicshell`,
  `gamelogic`). The lobby no longer makes a routing logic (slot 3 of its logics stays empty).
- `lanview`'s Internet functions that read the routing logic are shims for the old Internet screens in
  `ee_game/src/iced_ui` (lane K replaces them): each returns nothing and is marked
  "Shim: removed with the WON Internet stack". Delete them with those screens.

## Left (in dependency order)

1. InitLogic and AccountLogic (`logics`, `netlogicops`, `gamelogic::game_init_host`/`game_account_host`,
   `account_data`, `lanview/account`), then the Internet entry in `gameprv` (show the Internet/login screens).
2. With them: auth and login, CD keys, certificates, the directory, the request servers, the firewall test, the
   documents (`httpdoc`, `httpget`: also the promotion banner) and routing in `ee_won_net` (list (d)). `cppcore`,
   `cppnet` and `netmade` dispatch to all of them and lose those arms; `won_glue`'s core hooks lose
   `new_route_op`, `route_virtual` and `new_http_conn`.
3. Keep the peer authentication only if the LAN join still needs it; else `peerauth`/`peerobj`/`peerop`/`hostauth`
   and the crypto (`auth`, `elgamal`, `bigint`, `der`, `blowfish`) can go too.
4. The calls kept only for their numbers (`EeWonPersistCall`'s friends, last room and reconnect id,
   `EeWonStagingCall::HostGame`/`HandleKicked`): drop them when their goldens are regenerated.
5. After lane K: the shims in `lanview` and the old Internet screens.
