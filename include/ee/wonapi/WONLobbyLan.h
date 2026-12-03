// LAN and direct-connect play: LobbyLanClient, LobbyLanSocket and LanLogic
#ifndef EE_WONAPI_WONLOBBYLAN_H
#define EE_WONAPI_WONLOBBYLAN_H
#include "ee/wonapi/WONLobbyLogic.h"
#include "ee/wonapi/WONLobbyModel.h"
namespace WONAPI {

// RTTI 0x8559d8; 0x30 bytes (allocated at 0x7e0ada and 0x7e37f6); LobbyClient is 0x2c bytes.
// mSocket does not own the socket; the socket owns this client.
class LobbyLanClient : public LobbyClient {
public:
    LobbyLanClient() : mSocket(NULL) {}
    // Implicit destructor (0x7e0f80): tail-calls the base without writing its own vtable pointer.
    RefCount* mSocket; // 0x2c, the LobbyLanSocket, not owned; the socket owns this client at 0xa0
};

// (LobbyLanSocket is Rust-made since R6 WON round 53: ee_won_net netmade.rs ee_won_netmade_lan_socket)

// LanLogic: 0xb8 bytes in the original (allocated at 0x762f7f); vtable slots as NetLogic's.
// A Rust object since round 20 (rust/crates/ee_won_lobby/src/lanobj.rs): its methods and state are Rust's (since WONLobby
// round 11 also the members the shell held: the client list, the LAN and direct-connect games, this player's
// client, the sockets and their set, the timers, the discovery address, the join password: lanown.rs), its calls out
// the host's ops (WONLobby/LobbyLogicHost.cpp). Since R6 WON round 36 it is the RustLogic of kind Lan
// (ee/wonapi/WONLobbyLogic.h): its methods are the shell's NetLogic calls and Call(EeWonLanCall, ..), its dialogs
// the shell's slots, named here. (Its room spec, GetRoomSpec(), was 8.)
enum { kLanDirectConnect, kLanName, kLanPort, kLanPassword }; // mDialog: 0x40 .. 0x4c
}
#endif
