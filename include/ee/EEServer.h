// C:\EEX\Empire Earth\Communications\EEServer.h (RECONSTRUCTION; file name inferred). The game's lock-step server
// (RTTI EEServer > NESynchronousServer > NESynchronousCommunications; vtable 0x43e384; ctor 0xca90f; sizeof 0x350).
// The lobby only dynamic_casts gCommunications to it.
// Requires lle/NESynchronousServer.h.
#ifndef EE_EESERVER_H
#define EE_EESERVER_H

#include "rust/sim/records.h"
#include <map>
#include <set>

class EEGameOptionsPlayer;
extern "C" uint8_t ee_gamecpp_server_send_to_slot(uint8_t lobby);   // gamecpp session_objs.rs

// The plain tail (mVoted .. mHasLeftGame) is the Rust record EeServerFields (ee_sim records.rs), the second base.
class EEServer : public NESynchronousServer, public EeServerFields {
public:
    // 0xca90f (argument names are provisional; the SP random map: (UWideString("EEName"), gU5308A0, 0, 0, true, true))
    EEServer(UWideString& inName, unsigned long inNetworkAdapter, unsigned long inCurrentCommunicationsTick, unsigned long inCurrentPhysicsTick, bool inAllowNewConnections, bool inAnnounce);
#ifdef __clang__
    // VC6 bound temporaries to the non-const reference parameters above; clang does not. These const overloads
    // forward to them (clang build only; remove once the parameters themselves are const).
    EEServer(const UWideString& inName, unsigned long inNetworkAdapter, unsigned long inCurrentCommunicationsTick,
             unsigned long inCurrentPhysicsTick, bool inAllowNewConnections, bool inAnnounce)
        : EEServer(const_cast<UWideString&>(inName), inNetworkAdapter, inCurrentCommunicationsTick, inCurrentPhysicsTick,
                   inAllowNewConnections, inAnnounce) {}
#endif
    // 0xcaa86 (??_G 0xcaa6a; port: not virtual: gCommunications is deleted by its kind, ee/EECommunications.h)
    ~EEServer();
    // (the engine's callbacks, the original's vtable 0x43e384 slots +0x04..+0x6c (EEServer.cpp 0xca90f..0xcd4f9), and
    // the members they called (the connection requests, the boots and removals, the lobby's input, the votes, the
    // laggers, the slot info, the connection response, the refused client, the free slot, the warning sound, the
    // transfer status): gamecpp session_objs.rs ee_gamecpp_server_game_host over ee_netmsg session.rs)
    // 0xcbc02: a lobby slot's network slot, 0xff if none (the map at +0x214 and GetLobbySlot 0xcbc35, the key of a
    // value, are Rust's: gamecpp session_objs.rs SEND_TO_SLOTS)
    unsigned char GetSendToSlot(unsigned char inPlayer) { return ee_gamecpp_server_send_to_slot(inPlayer); }

    // Layout from the ctor 0xca90f (the locks are named by its asserts). Other names are provisional.
    TSCriticalSection* mAttemptToRemovePlayerLock;   // +0x208
    TSCriticalSection* mSearchForSlotLock;  // +0x20c
    TSCriticalSection* mFastSelectionLock;  // +0x210 (EEMessage's selection executes hold it)
    std::map<unsigned char, bool> mBehindFirewall;  // +0x220 (FilterPlayerInput: each client slot's NEMClientConnectionRequest
                                            //  firewall flag; its own _Tree COMDATs: a second map type)
};
// the locks where gamecpp session_objs.rs ServerObject reads them: after the record (no vtable)
static_assert(sizeof(NESynchronousServer) == 3 * sizeof(void*)
                  && offsetof(EEServer, mAttemptToRemovePlayerLock) == (3 * sizeof(void*) + sizeof(EeServerFields) + 7) / 8 * 8
                  && offsetof(EEServer, mFastSelectionLock) == offsetof(EEServer, mAttemptToRemovePlayerLock) + 2 * sizeof(void*),
              "gamecpp session_objs.rs ServerObject");

// (CancelGameCallback, the callback after the host left: ee/EEClient.h)
class NEProtocol;
// 0x296c89 (User Interface Thread; provisional name): the local address to publish (the protocol's, or WON's)
UWideString& EEGetLocalAddress(NEProtocol* inProtocol, unsigned long inAdapter);

// 0x4bb878 (.data; EEServer.cpp's; also read by the lobby): the default colour of each player slot
// {0, 1, 4, 9, 2, 15, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15} (provisional name)
extern long gDefaultPlayerColors[16];

#include "ee/EEClient.h"
// Deletes the game's communications by its kind (no vtable: the server's or the client's; NULL: nothing)
inline void EEDeleteCommunications(NESynchronousCommunications* inCommunications)
{
    if (inCommunications != NULL && inCommunications->IsServer())
        delete static_cast<EEServer*>(inCommunications);
    else if (inCommunications != NULL)
        delete static_cast<EEClient*>(inCommunications);
}
// dynamic_cast<EEServer*> and dynamic_cast<EEClient*> by the kind (NULL stays NULL)
inline EEServer* EEServerCast(NESynchronousCommunications* inCommunications)
{
    return inCommunications != NULL && inCommunications->IsServer() ? static_cast<EEServer*>(inCommunications) : NULL;
}
inline EEClient* EEClientCast(NESynchronousCommunications* inCommunications)
{
    return inCommunications != NULL && inCommunications->IsClient() ? static_cast<EEClient*>(inCommunications) : NULL;
}

#endif
