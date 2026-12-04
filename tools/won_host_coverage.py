"""Checks that every value of the WON lobby's host enums has an answer: a `case` in the C++ host, an arm of the
Rust function that answers it in the game (modelobj.rs's `ctl_op`, ...), or an entry of ALLOWED with its reason.

Round 13's LAN capture comparison found host cases a move had lost (every member of a new event read 0): the
goldens' scripted hosts answer every op themselves, so only this check (and a live game) sees the C++ host's
switch. Run it after any change to a lobby host or to the Rust enums it answers:

    python -I tools/won_host_coverage.py            # prints the values without an answer; exit 1 if any
    python -I tools/won_host_coverage.py -v         # also each enum's counts

A value is answered by a host when the host's files hold `case <anything>::<Value>:` (a `typedef` alias such as
`Op::` is fine); a value the C++ makes (the controls' events) must be named there (`E::<Value>`).
"""
import argparse
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
LOBBY = ROOT / "src" / "Empire Earth" / "WONAPI" / "WONLobby"
GUI = ROOT / "src" / "Empire Earth" / "WONAPI" / "WONGUI"
HDR = ROOT / "include" / "rust"
RS = ROOT / "rust" / "crates"

# (the C enum, its generated header, the C++ host files, the Rust answering files and function, values allowed
# without a case and why)
CHECKS = [
    dict(enum="EeWonLobbyCtlOp", header="won_lobby/lobbyctl.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         rust=[(RS / "ee_won_lobby" / "src" / "modelobj.rs", "ctl_op"),
               (RS / "ee_won_lobby" / "src" / "gameprv.rs", "ctl_op"),
               (RS / "ee_won_lobby" / "src" / "persistobj.rs", "ctl_op"),
               (RS / "ee_won_lobby" / "src" / "rows.rs", "ctl_op"),
               # R6 WON GUI round 43: a text row's TextListItem virtuals (ee_won_gui itemobj.rs)
               (RS / "ee_won_lobby" / "src" / "rows.rs", "text_row_op"),
               # the rows' shells, Rust-made (R6 WON round 52)
               (RS / "ee_won_lobby" / "src" / "rows.rs", "shell_op"),
               (RS / "ee_won_lobby" / "src" / "lobbyevt.rs", "ctl_op"),
               (RS / "ee_won_lobby" / "src" / "widgets.rs", "ctl_op"),
               # the widgets', settings', strings' and events' cases (R6 WON lobby/net 45)
               (RS / "ee_won_lobby" / "src" / "ctlgame.rs", "ctl_op"),
               # the game's Find and FindOptional of the Rust-made types (R6 WON round 54)
               (RS / "ee_won_lobby" / "src" / "lobbyctl.rs", "game_find", True),
               # the chat's links and the small ops (R6 WON round 55: ChatOp's and LobbyCtrlHost's cases)
               (RS / "ee_won_lobby" / "src" / "chatlink.rs", "ctl_op", True),
               (RS / "ee_won_lobby" / "src" / "lobbyctl.rs", "game_small"),
               (RS / "ee_won_lobby" / "src" / "lobbyctl.rs", "game_string_op"),
               (RS / "ee_won_lobby" / "src" / "lobbyctl.rs", "game_image_op"),
               # the cases whose statements are Rust (R6 WONLobby round 29)
               (RS / "ee_won_lobby" / "src" / "hostops.rs", "ctl_op"),
               # LobbyNetCtrlHost.cpp's compound cases (R6 WON round 35)
               (RS / "ee_won_lobby" / "src" / "hostops.rs", "split_op"),
               # the lobby config's reads from its record (R6 WON lobby and network round 41)
               (RS / "ee_won_lobby" / "src" / "hostops.rs", "game_ctl_op"),
               # the texts, the events' members and the text rows' members (R6 WON GUI round 40)
               (RS / "ee_won_lobby" / "src" / "lobbytext.rs", "ctl_op")],
         # hostops.rs's split_op still composes TextBytes, TextAppend(Bytes) and ParserCommandText from these for
         # won_ctl35's world; in the game lobbytext.rs answers the three whole (R6 WON GUI round 40)
         allowed={v: "the game's compound is lobbytext.rs's (no host statement); won_ctl35's world answers it"
                  for v in ("BytesOfText", "TextTake", "TextStartEmpty", "TextAppendText", "TextAppendRaw",
                            "TextAppendParserPrefix", "TextAppendParserCommand", "TextAppendQuoteOpen",
                            "TextAppendParserTarget", "TextAppendQuoteClose", "TextHeldOut", "TextDrop")}),
    # the generic widget shells' calls out (R6 WONLobby round 20): the C++ host answers what the base classes'
    # Rust objects do not (shell.rs Sh routes the component's, button's and MS button's calls to them in the game)
    dict(enum="EeWonShellHostOp", header="won_gui/shell.h", hosts=[],
         # R6 WON GUI round 37: the references are the game's reference function's (gamewin.rs rf)
         rust=[(RS / "ee_won_gui" / "src" / "shell.rs", "host", True),
               # R6 WON GUI round 38: the message box's window calls on a game window (gamewin.rs)
               (RS / "ee_won_gui" / "src" / "gamewin.rs", "msgbox_op", True),
               # R6 WON GUI round 48: the layouts, Component calls and button copies in the game (shell.rs)
               (RS / "ee_won_gui" / "src" / "shell.rs", "game_host_op"),
               # R6 WON round 52: the makings are the game's Rust host (WindowManager.cpp's C++ host gone)
               (RS / "ee_won_gui" / "src" / "shell.rs", "ee_won_shell_game_host", True)],
         allowed=dict({v: "a base class's Rust object answers it in the game (shell.rs Sh); a driver's host otherwise"
                       for v in ("Comp", "Btn", "MsBtn", "Call")},
                      # R6 WON GUI round 45: the kind's base call is the layers below the shell's (Sh::base)
                      Base="the layers below the shell's answer it in the game (shell.rs Sh::base); a driver's host otherwise",
                      # R6 WON GUI round 46: the skin layouts' calls are the game's before the host's
                      SkinCall="gamehost.rs skin_op answers it in the game; a driver's host otherwise")),
    # the images' calls out (R6 WONLobby round 24: imgobj.rs): every one the images' host answers
    dict(enum="EeWonImageHost", header="won_gui/imgobj.h", hosts=[LOBBY / "WONLobbyPrv.cpp"],
         rust=[(RS / "ee_won_gui" / "src" / "imgobj.rs", "href", True),
               # R6 WON GUI round 39: the Graphics is gfxrun.rs's record, made and run there in the game
               (RS / "ee_won_gui" / "src" / "gfxrun.rs", "image_host_op"),
               # R6 WON round 52: a new image's handle Rust-made, the offscreen image and the decode gamewin.rs's
               (RS / "ee_won_gui" / "src" / "imgobj.rs", "wrap", True),
               (RS / "ee_won_gui" / "src" / "gamewin.rs", "image_game_op", True)], allowed={}),
    # the component configs' calls out (R6 WONLobby round 25: compcfg.rs): every one the configs' host answers
    dict(enum="EeWonCcOp", header="won_gui/compcfg.h", hosts=[],
         # R6 WON GUI round 48: the one-statement cases in the game (cfggame.rs)
         # R6 WON round 53: ComponentConfig's hooks (compcfg.rs Cx::game_virtual)
         # R6 WON round 54: ConfigObject's group calls on the Rust groups (compcfg.rs Cx::group_op)
         # R6 WON round 56: CcHost moved to compcfg.rs rust_cc_host (WindowManager.cpp deleted)
         rust=[(RS / "ee_won_gui" / "src" / "cfggame.rs", "cc_op"), (RS / "ee_won_gui" / "src" / "compcfg.rs", "game_virtual"),
               (RS / "ee_won_gui" / "src" / "compcfg.rs", "group_op"), (RS / "ee_won_gui" / "src" / "compcfg.rs", "rust_cc_host")],
         allowed={**{v: "R6 WON GUI round 41: the game decodes its sounds in compcfg.rs (soundobj.rs); the drivers' world "
                     "answers it (tests/won/drv/won_drv_CompCfg_Sound.inl)"
                  for v in ("SoundDescNew", "SoundDescFlags", "SoundDescPath", "SoundDecode", "SoundDescFree")},
                  **{v: "R6 WON round 54: the game reads a group start on its Rust group (compcfg.rs read_group_start, no "
                        "string locals); the drivers' worlds answer it"
                     for v in ("StrNew", "StrTake", "StrFree", "ReadGroupStart")},
                  **{v: "R6 WON round 54 (E): the game has no C++ glue function or config factory left (resource.rs, "
                        "eeresource.rs, lobbyalloc.rs); the drivers' worlds answer it"
                     for v in ("AllocConfig", "Glue")},
                  "SetMessage": "R6 WON round 54: the game's message is the exception channel's (exc.rs); the drivers' "
                                "frames take it"}),
    dict(enum="EeWonCcKind", header="won_gui/compcfg.h", hosts=[],
         rust=[], allowed={v: "R6 WON round 34: compcfg.rs's ref_op picks the kind's AddRef / Release op (no C++ case)"
                           for v in ("Config", "Res", "Image", "Font", "Sound", "Component")}),
    # the lobby events' members are read in Rust (R6 WONLobby round 18)
    dict(enum="EeWonLobbyCtlEvField", header="won_lobby/lobbyctl.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         rust=[(RS / "ee_won_lobby" / "src" / "lobbyevt.rs", "ctl_op"),
               # a WONGUI event's chat link: hostops.rs picks it (EvTlaLink, R6 WON round 35)
               (RS / "ee_won_lobby" / "src" / "hostops.rs", "split_op", True)],
         allowed={}),
    dict(enum="EeWonLobbyCtlItemField", header="won_lobby/lobbyctl.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         rust=[(RS / "ee_won_lobby" / "src" / "rows.rs", "ctl_op"),
               # the host's fields, one op each (R6 WON round 35)
               (RS / "ee_won_lobby" / "src" / "hostops.rs", "item_op", True)], allowed={}),
    # the C++ makes these (CtlEventOf maps a ComponentEvent's type to one): each must be made somewhere
    dict(enum="EeWonLobbyCtlEvent", header="won_lobby/lobbyctl.h", mentions=True,
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         # the event's type maps to them in Rust (R6 WONLobby round 29: evmap.rs)
         rust=[(RS / "ee_won_lobby" / "src" / "evmap.rs", "ctl_event_of", True)], allowed={}),
    dict(enum="EeWonLobbyCtlType", header="won_lobby/lobbyctl.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         # the Rust-made types and the colour button are found in Rust (R6 WON round 54)
         rust=[(RS / "ee_won_lobby" / "src" / "lobbyctl.rs", "game_find", True)], allowed={}),
    # the strings go out as resource rows (R6 WONLobby round 17): each named in its table
    dict(enum="EeWonLobbyCtlString", header="won_lobby/lobbyctl.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"], rust=[(RS / "ee_won_lobby" / "src" / "lobbyctl.rs", "string_row", True)],
         allowed={}),
    dict(enum="EeWonLobbyPopupString", header="won_lobby/lobbypopup.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"], rust=[(RS / "ee_won_lobby" / "src" / "lobbypopup.rs", "string_row", True)],
         allowed={}),
    # the dialogs' strings: the lobby's as rows, the EE game's two by the host (EeString); Empty is the original's
    # empty default
    dict(enum="EeWonLobbyDlgString", header="won_lobby/lobbydlg.h", mentions=True,
         hosts=[LOBBY / "WONLobbyPrv.cpp"], rust=[(RS / "ee_won_lobby" / "src" / "lobbydlg.rs", "string_row", True),
                                                (RS / "ee_won_lobby" / "src" / "ctlgame.rs", "dlg_op", True)],
         allowed={"Empty": "the original switch's empty default (string_row None, EeString's empty answer)"}),
    dict(enum="EeWonLobbyCtlImage", header="won_lobby/lobbyctl.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"], rust=[(RS / "ee_won_lobby" / "src" / "rows.rs", "icon_res", True)],
         allowed={}),
    dict(enum="EeWonLobbyCtlClientTest", header="won_lobby/lobbyctl.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"], rust=[(RS / "ee_won_lobby" / "src" / "rows.rs", "client_is")], allowed={}),
    dict(enum="EeWonLobbyCtlPref", header="won_lobby/lobbyctl.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"], rust=[(RS / "ee_won_lobby" / "src" / "persistobj.rs", "pref_flag")],
         allowed={}),
    dict(enum="EeWonLobbyCtlLinkField", header="won_lobby/chatctl.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         rust=[(RS / "ee_won_lobby" / "src" / "hostops.rs", "link_op", True)], allowed={}),
    dict(enum="EeWonRouteLogicOp", header="won_lobby/routelogic.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         rust=[(RS / "ee_won_lobby" / "src" / "modelobj.rs", "route_op"),
               # the server list and game list ops (R6 WON lobby and network round 40)
               (RS / "ee_won_lobby" / "src" / "modelobj.rs", "route_list_op"),
               (RS / "ee_won_lobby" / "src" / "modelobj.rs", "route_record_op_in"),
               (RS / "ee_won_lobby" / "src" / "routelogic.rs", "conn_request"),
               (RS / "ee_won_lobby" / "src" / "persistobj.rs", "route_op"),
               (RS / "ee_won_lobby" / "src" / "netops.rs", "route_op"),
               # the cases whose statements are Rust (R6 WON round 32)
               (RS / "ee_won_lobby" / "src" / "netlogicops.rs", "route_op"),
               # the texts' reads and the events' members (R6 WON GUI round 40)
               (RS / "ee_won_lobby" / "src" / "lobbytext.rs", "route_op"),
               # the completions and runs (R6 WON lobby and network round 40)
               (RS / "ee_won_lobby" / "src" / "logicshell.rs", "route_op"),
               # R6 WON round 57: RoutingHost in Rust
               (RS / "ee_won_lobby" / "src" / "gamelogic.rs", "game_routing_host")],
         allowed={v: "R6 WON lobby and network round 42: the game answers ConnAdvertise whole (logicshell.rs route_op "
                     "over modelbuf.rs summary_bytes); netlogicops.rs's composition of it reaches the drivers' hosts only"
                  for v in ("BufNew", "GameWriteSummary", "ConnCreateGameObject")}),
    dict(enum="EeWonLobbyDlgOp", header="won_lobby/lobbydlg.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         rust=[# the references (ee_won_net rc.rs, R6 WON lobby and network round 44)
               (RS / "ee_won_lobby" / "src" / "hostops.rs", "dlg_ref"),
               (RS / "ee_won_lobby" / "src" / "lobbydlg.rs", "game_op"),
               (RS / "ee_won_lobby" / "src" / "lobbydlg.rs", "comp_op"),
               # the widget ops through the widget registry (R6 WONLobby round 19)
               (RS / "ee_won_lobby" / "src" / "widgets.rs", "dlg_op"),
               (RS / "ee_won_lobby" / "src" / "ctlgame.rs", "dlg_op"),
               # a lobby game's setters and reads (R6 WON lobby/net round 44)
               (RS / "ee_won_lobby" / "src" / "modelobj.rs", "dlg_op"),
               # the compound cases composed in Rust over one-statement cases (R6 WON round 34)
               (RS / "ee_won_lobby" / "src" / "dlgsplit.rs", "game_op"),
               # the texts and the events' members (R6 WON GUI round 40)
               (RS / "ee_won_lobby" / "src" / "lobbytext.rs", "dlg_op"),
               (RS / "ee_won_lobby" / "src" / "gameprv.rs", "dlg_op")],
         allowed={"Find": "R6 WON round 55: lobbydlg.rs's op answers it in the game (game_find, the slot's type checked there)"}),
    dict(enum="EeWonLobbyPopupOp", header="won_lobby/lobbypopup.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         rust=[(RS / "ee_won_lobby" / "src" / "modelobj.rs", "popup_op"),
               (RS / "ee_won_lobby" / "src" / "widgets.rs", "popup_op"),
               (RS / "ee_won_lobby" / "src" / "ctlgame.rs", "popup_op"),
               (RS / "ee_won_lobby" / "src" / "lobbypopup.rs", "game_string_op"),
               # the lobby config's reads from its record (R6 WON lobby and network round 41)
               (RS / "ee_won_lobby" / "src" / "lobbypopup.rs", "op"),
               (RS / "ee_won_lobby" / "src" / "lobbytext.rs", "popup_op")], allowed={}),
    dict(enum="EeWonLobbyOp", header="won_lobby/lobbyhost.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         rust=[(RS / "ee_won_lobby" / "src" / "hostops.rs", "lobby_ref"),
               (RS / "ee_won_lobby" / "src" / "modelobj.rs", "lobby_op"),
               (RS / "ee_won_lobby" / "src" / "lanown.rs", "op"),
               (RS / "ee_won_lobby" / "src" / "lobbyevt.rs", "lobby_op"),
               (RS / "ee_won_lobby" / "src" / "persistobj.rs", "lobby_op"),
               (RS / "ee_won_lobby" / "src" / "netops.rs", "lobby_op"),
               # the cases whose statements are Rust (R6 WONLobby round 29)
               (RS / "ee_won_lobby" / "src" / "lobbyops.rs", "lobby_op"),
               # LanLogic's peer authentication run (R6 WON lobby and network round 41)
               (RS / "ee_won_lobby" / "src" / "logicshell.rs", "lobby_op"),
               # the lobby config's reads from its record (R6 WON lobby and network round 41)
               (RS / "ee_won_lobby" / "src" / "lobbyops.rs", "game_lobby_op"),
               # the logics' ops on the model shells and the saves of the settings (R6 WON round 55)
               (RS / "ee_won_lobby" / "src" / "modelobj.rs", "game_lobby_op"),
               (RS / "ee_won_lobby" / "src" / "persistobj.rs", "game_lobby_op"),
               (RS / "ee_won_lobby" / "src" / "lobbytext.rs", "lobby_op"),
               # R6 WON round 57: ee_won_lobbycpp_call in Rust
               (RS / "ee_won_lobby" / "src" / "gamelogic.rs", "game_lobbycpp_host")],
         allowed={v: "R6 WON lobby and network round 42: the game answers LanSummaryTake whole (lobbyops.rs game_lobby_op "
                     "over modelbuf.rs summary_bytes); lobbyops.rs's composition of it reaches the drivers' hosts only"
                  for v in ("GameWriteSummary", "WbufSink")}),
    dict(enum="EeWonLogicOp", header="won_lobby/logics.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         # the cases whose statements are Rust (R6 WON round 32)
         rust=[(RS / "ee_won_lobby" / "src" / "netlogicops.rs", "logic_op"),
               # the ping logic's reads and writes of a game's members (R6 WON lobby/net round 44)
               (RS / "ee_won_lobby" / "src" / "netlogicops.rs", "game_model_op"),
               # InitLogic's texts (R6 WON GUI round 40)
               (RS / "ee_won_lobby" / "src" / "lobbytext.rs", "logic_op"),
               # the one-call cases answered in Rust (R6 WON round 39)
               (RS / "ee_won_lobby" / "src" / "netlogicops.rs", "prv_op"),
               # the dir servers' failure note (R6 WON lobby and network round 41)
               (RS / "ee_won_lobby" / "src" / "netlogicops.rs", "game_only_op"),
               # the ping logic's completions, runs, receive and tracker (R6 WON lobby and network round 40)
               (RS / "ee_won_lobby" / "src" / "logicshell.rs", "logic_op"),
               # R6 WON round 57: InitHost, AccountHost, PingLogicHost in Rust
               (RS / "ee_won_lobby" / "src" / "gamelogic.rs", "game_init_host"),
               (RS / "ee_won_lobby" / "src" / "gamelogic.rs", "game_account_host"),
               (RS / "ee_won_lobby" / "src" / "gamelogic.rs", "game_ping_host")],
         # R6 WON round 40: a ping op's body answers these itself in the game (logics.rs run_hook, elapsed); the
         # drivers' hosts otherwise
         allowed={v: "the ping op's Rust body answers it on its real op (logics.rs)" for v in ("RequestSend", "Elapsed")}
         | {"DocBytes": "R6 WON round 40: the game reads the document from the op's Rust op (netlogicops.rs "
                        "game_doc_bytes); the drivers' hosts otherwise"}),
    dict(enum="EeWonEeGameOp", header="won_lobby/eegame.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],  # (EELobbyGameHost.cpp's until WON lobby/net 43)
         rust=[(RS / "ee_won_lobby" / "src" / "modelobj.rs", "eegame_op"),
               # the cases on Rust objects (WON lobby/net 43)
               (RS / "ee_won_lobby" / "src" / "eegame.rs", "game_rust_op"),
               # the game room message's buffer and send, the same-team box (R6 WON round 53)
               (RS / "ee_won_lobby" / "src" / "eegame.rs", "real_game_op"),
               # the network entry points over the game's NetHost (R6 WON lobby and network round 41)
               (RS / "ee_won_lobby" / "src" / "eegame.rs", "op"),
               # the transfer's file name on its Rust record (R6 WON lobby and network round 41)
               (RS / "ee_won_lobby" / "src" / "eegame.rs", "xfer_name_op"),
               # the game's map types and checksum (R6 WON lobby and network round 46)
               (RS / "ee_game" / "src" / "won_glue.rs", "eegame_layer"),
               # the compound cases composed in Rust over one-statement cases (R6 WON round 34)
               (RS / "ee_won_lobby" / "src" / "eesplit.rs", "game_op"),
               (RS / "ee_won_lobby" / "src" / "lobbytext.rs", "eegame_op"),
               # R6 WON round 57: EELobbyGameHost in Rust
               (RS / "ee_won_lobby" / "src" / "gamelogic.rs", "game_ee_game_host")], allowed={}),
    # the saved game transfer's calls out (R6 WONLobby round 28: its network ops netops.rs's in the game)
    dict(enum="EeWonEeXferOp", header="won_lobby/eexfer.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         rust=[(RS / "ee_won_lobby" / "src" / "netops.rs", "xfer_op"),
               (RS / "ee_won_lobby" / "src" / "eesplit.rs", "xfer_op"),
               # the send op a socket op of eexfer.rs's body (R6 WON lobby and network round 41)
               (RS / "ee_won_lobby" / "src" / "eexfer.rs", "game_xfer_op")],
         allowed={v: "R6 WON round 41: the send op's body waits and sends on its own socket op in the game "
                     "(eexfer.rs SocketBody); the drivers' hosts otherwise" for v in ("WaitForWrite", "Send", "TimeLeft")}),
    dict(enum="EeWonEeGlueOp", header="won_lobby/eeglue.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         # the multi-statement cases composed in Rust over one-statement cases (R6 WON round 32)
         rust=[(RS / "ee_won_lobby" / "src" / "gluesplit.rs", "game_op"),
               # the EE glue's allocators (R6 WON round 54: lobbyalloc.rs glue)
               (RS / "ee_won_lobby" / "src" / "lobbyalloc.rs", "glue"),
               # the one-call cases on the game's Rust objects (R6 WON lobby/net round 44)
               (RS / "ee_won_lobby" / "src" / "gluesplit.rs", "game_one"),
               # the lobby config's reads from its record (R6 WON lobby and network round 41)
               (RS / "ee_won_lobby" / "src" / "eeglue.rs", "op"),
               # the options' and players' plain fields on their records (R6 WON lobby and network round 41)
               (RS / "ee_game" / "src" / "won_glue.rs", "field"),
               (RS / "ee_game" / "src" / "won_glue.rs", "set"),
               # the cases on the game's Rust objects, ahead of the C++ host (R6 WON lobby and network round 45)
               (RS / "ee_game" / "src" / "won_glue.rs", "host"),
               # the options, locks, players, communications, UI thread and surfaces (R6 WON lobby and network round 46)
               (RS / "ee_game" / "src" / "won_glue.rs", "game_host"),
               # the files, names, saved game, connection requests, communications and lobby window (R6 WON round 52)
               (RS / "ee_game" / "src" / "won_glue.rs", "lobby_host")],
         allowed={v: "R6 WON GUI round 40: the game's StringUnits reads the units in place (gluesplit.rs); won_split32's world answers it"
                  for v in ("StringLength", "StringUnitAt")}),
    dict(enum="EeWonDlgLogicOp", header="won_lobby/dlglogic.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         rust=[(RS / "ee_won_lobby" / "src" / "logicsplit.rs", "dlg_op"),
               (RS / "ee_won_lobby" / "src" / "gameprv.rs", "dlglogic_op"),
               # the components' members and calls (R6 WON lobby/net round 44)
               (RS / "ee_won_lobby" / "src" / "widgets.rs", "dlglogic_op"),
               # the dialogs' texts on their Rust objects (R6 WON GUI round 40)
               (RS / "ee_won_lobby" / "src" / "lobbytext.rs", "dlglogic_op"),
               # the status op's run (R6 WON lobby and network round 40)
               (RS / "ee_won_lobby" / "src" / "logicshell.rs", "dlg_op")],
         # logicsplit.rs still composes StatusSetStatus and OkCancelSetText from these for its drivers' worlds
         allowed={v: "R6 WON GUI round 40: the game's compound is lobbytext.rs's (dlglogic_op); the worlds answer it"
                  for v in ("StatusTextOf", "StatusSetHeldText", "StatusTextDrop", "ButtonTextSet", "OkCancelSetHeldText")}),
    # the lobby's network entry points (R6 WON round 32: netdisp.rs; LobbyStagingSupport.cpp's host, WONLobbyPrv.cpp's since round 41)
    dict(enum="EeWonNetDispOp", header="won_lobby/netdisp.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         # whether we host the game, over the staging logic (R6 WON lobby and network round 41)
         rust=[(RS / "ee_won_lobby" / "src" / "netdisp.rs", "game_op"),
               (RS / "ee_won_lobby" / "src" / "gameprv.rs", "netdisp_op")], allowed={}),
    # running the lobby (R6 WON round 32: lobbyrun.rs; LobbyRunState.cpp's host)
    # the lobby's sounds' host: all of it Rust in the game (ee_game won_glue.rs, R6 WON lobby and network round 45)
    dict(enum="EeWonEeSoundOp", header="won_lobby/eesound.h", hosts=[],
         rust=[(RS / "ee_game" / "src" / "won_glue.rs", "sound_host")], allowed={}),
    dict(enum="EeWonRunOp", header="won_lobby/lobbyrun.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         # the pings over the lobby's ping logic (R6 WON lobby and network round 41); the lobby music and the logon
         # sound are soundobj.rs's in the game (R6 WON GUI round 41)
         rust=[(RS / "ee_won_lobby" / "src" / "lobbyrun.rs", "game_run_op"),
               (RS / "ee_won_lobby" / "src" / "lobbyrun.rs", "call"),
               (RS / "ee_won_lobby" / "src" / "lobbyrun.rs", "game_window_op"),
               (RS / "ee_won_lobby" / "src" / "gameprv.rs", "run_op")], allowed={}),
    # the lobby's root screen (R6 WON round 32: rootscreen.rs; its host RootScreen.cpp's, in WONLobbyPrv.cpp since round 41)
    dict(enum="EeWonRootScreenOp", header="won_lobby/rootscreen.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         # the scalar members are RootScreen's record (R6 WON lobby and network round 41)
         rust=[(RS / "ee_won_lobby" / "src" / "rootscreen.rs", "game_call")],
         allowed={"EventControlId": "R6 WON GUI round 40: rootscreen.rs's op reads it in the game (lobbytext.rs); the tests' hosts answer it"}),
    # the game's WON front end (R6 WON round 31: wonnet.rs; its host's statements are ee/EEWonNetHost.inl)
    dict(enum="EeWonNetOp", header="won_lobby/wonnet.h",
         hosts=[ROOT / "tests" / "won" / "won_wonnet_host.inl"],
         # the routing connection's calls over its Rust objects (R6 WON lobby and network round 41)
         rust=[(RS / "ee_won_lobby" / "src" / "wonnet.rs", "game_routing_op")], allowed={}),
    # the WONGUI component hosts' one-statement cases (R6 WON round 32: guisplit.rs composes them; checked from the
    # round's first value on: the older ops are answered by the components' Rust objects and hosts this tool does
    # not follow)
    dict(enum="EeWonGuiOp", header="won_gui/guihost.h", since="ClipboardText",
         hosts=sorted(GUI.glob("*.cpp")),
         rust=[(RS / "ee_won_gui" / "src" / "guisplit.rs", fn)
               for fn in ("text_op", "input_op", "label_op", "split_op", "list_op", "wm_op")] +
              # R6 WON GUI round 37: a game window's and the manager's own Rust parts (gamewin.rs)
              [(RS / "ee_won_gui" / "src" / "gamewin.rs", fn) for fn in ("win_op", "wm_ref_op", "wm_game_op")] +
              # R6 WON GUI round 38: the list and text areas' scroll-pane and Component statements, the children's, in the game
              [(RS / "ee_won_gui" / "src" / "gamewin.rs", fn) for fn in ("list_host_op", "child_op")] +
              # R6 WON GUI round 40: the text area's segments, its link and its copy, in the game
              [(RS / "ee_won_gui" / "src" / "gamewin.rs", "text_host_op")] +
              # R6 WON GUI round 41: the input box's own members, in the game
              [(RS / "ee_won_gui" / "src" / "inputobj.rs", "game_host_op")] +
              # R6 WON GUI round 41: the hosts' forwards to the widgets' Rust objects and the areas' members, in the game
              [(RS / "ee_won_gui" / "src" / "gamefwd.rs", fn) for fn in ("fwd_op", "area_op")] +
              # R6 WON GUI round 44: the widgets' own events made and delivered in Rust, in the game
              [(RS / "ee_won_gui" / "src" / "gamewin.rs", "common_op")] +
              # R6 WON GUI round 46: the former C++ hosts' cases and the Rust-made parts, in the game
              [(RS / "ee_won_gui" / "src" / "gamehost.rs", "gui_op")],
         allowed={"TextDrawSeg": "gamewin.rs text_host_op draws the segment before its match (R6 WON GUI round 44)"}),
    # the front end's screens (R6 WON round 32: wonfront.rs; its host's statements are ee/EEWonFrontHost.inl)
    # the front end's UI-thread action (R6 WON lobby and network round 37: wonaction.rs; ee/EEAWonNetHost.inl)
    dict(enum="EeWonActionOp", header="won_lobby/wonaction.h",
         hosts=[ROOT / "tests" / "won" / "won_action_host.inl"], rust=[], allowed={}),
    dict(enum="EeWonFrontOp", header="won_lobby/wonfront.h",
         hosts=[ROOT / "include" / "ee" / "EEWonFrontHost.inl"], rust=[], allowed={}),
    # R6 WON round 33 (lobby): WONLobbyPrv (lobbyprv.rs), the model's buffers (modelbuf.rs), ChatCtrl's link
    # (chatlink.rs), the controls' config readers (LobbyConfig a Rust record since round 40: lobbyconf.rs, no host) (lobbycfgrd.rs:
    # one host in LobbyNetCtrlHost.cpp since round 40)
    # R6 WON round 54 (E): the resource table's allocators in the game (lobbyalloc.rs prv)
    dict(enum="EeWonLobbyPrvOp", header="won_lobby/lobbyprv.h", hosts=[LOBBY / "WONLobbyPrv.cpp"],
         rust=[(RS / "ee_won_lobby" / "src" / "lobbyalloc.rs", "prv"),
               (RS / "ee_won_lobby" / "src" / "gameprv.rs", "game_prv_host")], allowed={}),
    # the lobby's top container (R6 WON lobby/net round 40: lobbyscreens.rs; LobbyContainer.cpp merged into WONLobbyPrv.cpp)
    dict(enum="EeWonLobbyScreensOp", header="won_lobby/lobbyscreens.h", hosts=[LOBBY / "WONLobbyPrv.cpp"], rust=[(RS / "ee_won_lobby" / "src" / "hostops.rs", "screens_ref"), (RS / "ee_won_lobby" / "src" / "lobbyscreens.rs", "game_op")], allowed={}),
    # (the game's answers all Rust since WON lobby/net 43: modelbuf.rs game_op; LobbyModelHost.cpp deleted)
    dict(enum="EeWonModelBufOp", header="won_lobby/modelbuf.h", hosts=[],
         rust=[(RS / "ee_won_lobby" / "src" / "modelbuf.rs", "game_op"),
               (RS / "ee_won_lobby" / "src" / "lobbytext.rs", "buf_op")], allowed={}),
    dict(enum="EeWonChatLinkOp", header="won_lobby/chatlink.h", hosts=[LOBBY / "WONLobbyPrv.cpp"], rust=[(RS / "ee_won_lobby" / "src" / "chatlink.rs", "new_link")], allowed={}),
    dict(enum="EeWonLobbyCfgRdOp", header="won_lobby/lobbycfgrd.h",
         hosts=[LOBBY / "WONLobbyPrv.cpp"],
         # R6 WON round 54: the reads and throws on the config's Rust object (lobbycfgrd.rs game_op)
         # R6 WON round 54 (E): every other op in the game (lobbycfgrd.rs game_more; the C++ host went)
         rust=[(RS / "ee_won_lobby" / "src" / "hostops.rs", "cfgrd_ref"), (RS / "ee_won_lobby" / "src" / "lobbycfgrd.rs", "game_op"),
               (RS / "ee_won_lobby" / "src" / "lobbycfgrd.rs", "game_more")], allowed={}),
    # R6 WON round 34 (net): the model's directory reads (dirread.rs)
    dict(enum="EeWonDirReadOp", header="won_lobby/dirread.h", hosts=[],
         rust=[(RS / "ee_won_lobby" / "src" / "dirread.rs", "game_op")], allowed={}),
    # R6 WON lobby and network round 35: the typed config values' containers (the drivers' C++ members since WON lobby/net 43), the logic manager, the error screen
    dict(enum="EeWonCfgValOp", header="won_net/cfgval.h",
         hosts=[ROOT / "tests" / "won" / "drv" / "won_drv_Config_ConfigObject.inl"], rust=[], allowed={}),  # (the drivers' only)
    dict(enum="EeWonLogicMgrOp", header="won_lobby/logicmgr.h", hosts=[LOBBY / "WONLobbyPrv.cpp"], rust=[(RS / "ee_won_lobby" / "src" / "hostops.rs", "logicmgr_ref"), (RS / "ee_won_lobby" / "src" / "lobbytext.rs", "logicmgr_op"), (RS / "ee_won_lobby" / "src" / "logicmgr.rs", "op")], allowed={}),
    dict(enum="EeWonErrScreenOp", header="won_lobby/errscreen.h", hosts=[LOBBY / "WONLobbyPrv.cpp"], rust=[(RS / "ee_won_lobby" / "src" / "gameprv.rs", "errscreen_op")],
         allowed={v: "R6 WON round 54: the game builds the dialog in Rust (errscreen.rs game_build, no op); won_logic35's world answers it"
                  for v in ("DialogNew DialogNoEscape BackgroundNew LabelNew LabelWrap LabelCenter LabelFit TextNew TextAppendError "
                            "LabelSetText OkTextNew ButtonNew ButtonFlags ButtonSize ButtonFocus LayoutBackground LayoutLabel "
                            "CenterButton LayoutButton VerticalNew VerticalAdd VerticalLayout AddBackground AddLabel AddButton "
                            "ButtonDrop OkTextDrop TextDrop LabelDrop BackgroundDrop DialogDrop").split()}),
    # R6 WON GUI round 35: the cursors' calls out (cursorobj.rs)
    # R6 WON GUI round 49: the game's host is Rust's (cursorobj.rs ee_won_cursor_game_host; the handles Rust-made)
    dict(enum="EeWonCursorOp", header="won_gui/cursorobj.h", hosts=[],
         rust=[(RS / "ee_won_gui" / "src" / "cursorobj.rs", "ee_won_cursor_game_host")], allowed={}),
]


def enum_values(header, name):
    text = (HDR / header).read_text(encoding="utf-8")
    # a type another module's header names lives in its crate's records header (xtask split.rs)
    records = (HDR / header).with_name("records.h")
    if records.exists():
        text += records.read_text(encoding="utf-8")
    m = re.search(r"enum class " + name + r"\b[^{]*\{(.*?)\n\};", text, re.S)
    if not m:
        return None
    body = re.sub(r"///[^\n]*", "", m.group(1))
    return [v for v in re.findall(r"^\s*(\w+)\s*(?:=[^,]*)?,", body, re.M)]


def host_cases(paths, mentions=False):
    found = set()
    for p in paths:
        if p.exists():
            text = p.read_text(encoding="utf-8", errors="replace")
            if mentions:
                found.update(re.findall(r"\b\w+::(\w+)\b", text))
            else:
                found.update(re.findall(r"case\s+(?:[\w]+::)*(\w+)\s*:", text))
    return found


def rust_arms(path, fn, mentions=False):
    """The `X::Value` names in the arms of the first `match` in `fn` (up to the function's end)."""
    if not path.exists():
        return set()
    text = path.read_text(encoding="utf-8")
    m = re.search(r"\bfn " + fn + r"\b", text)
    if not m:
        return None
    # the function's body: from its first `{` to the brace that closes it
    i = text.index("{", m.end())
    depth = 0
    for j in range(i, len(text)):
        if text[j] == "{":
            depth += 1
        elif text[j] == "}":
            depth -= 1
            if depth == 0:
                break
    body = text[i:j]
    if mentions:  # a table's entries (`S::Value` anywhere in the function)
        return set(re.findall(r"\b\w+::(\w+)\b", body))
    return set(re.findall(r"\b\w+::(\w+)\s*(?:\|[^=]*)?(?:\{[^}]*\})?\s*=>", body)) | \
        set(re.findall(r"\|\s*\w+::(\w+)", body))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("-v", "--verbose", action="store_true")
    a = ap.parse_args()
    bad = 0
    for c in CHECKS:
        values = enum_values(c["header"], c["enum"])
        if values is None:
            print(f"{c['enum']}: not in include/rust/{c['header']}")
            bad += 1
            continue
        if "since" in c:
            values = values[values.index(c["since"]):]
        cases = host_cases(c["hosts"], c.get("mentions", False))
        rust = set()
        for path, fn, *flag in c["rust"]:
            arms = rust_arms(path, fn, bool(flag and flag[0]))
            if arms is None:
                print(f"{c['enum']}: no fn {fn} in {path.relative_to(ROOT)}")
                bad += 1
                continue
            rust |= arms
        missing = [v for v in values if v not in cases and v not in rust and v not in c["allowed"]]
        if a.verbose or missing:
            print(f"{c['enum']}: {len(values)} values, {len(cases & set(values))} host cases, "
                  f"{len(rust & set(values))} answered in Rust, {len(missing)} without an answer")
        for v in missing:
            print(f"  {c['enum']}::{v}")
        bad += len(missing)
    print("won_host_coverage: " + ("PASS" if bad == 0 else f"FAIL ({bad})"))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
