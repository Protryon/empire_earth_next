// C:\EEX\Empire Earth\Communications\EEServer.h (RECONSTRUCTION; file name inferred). The game's lock-step server
// (RTTI EEServer > NESynchronousServer > NESynchronousCommunications; vtable 0x43e384; ctor 0xca90f; sizeof 0x350).
// The lobby only dynamic_casts gCommunications to it.
// Requires lle/NESynchronousServer.h.
#ifndef EE_EESERVER_H
#define EE_EESERVER_H

#include "rust/sim/records.h"
#include "rust/game/gamecpp.h"
#include "ee/EEGamePreferences.h"

// The plain tail (mVoted .. mHasLeftGame) is the Rust record EeServerFields (ee_sim records.rs), the second base.
class EEServer : public NESynchronousServer, public EeServerFields {
public:
    // 0xca90f (argument names are provisional; the SP random map: (UWideString("EEName"), gU5308A0, 0, 0, true, true)):
    // the lock-step rates from the game preferences, no vote or load running, its locks (gamecpp session_objs.rs)
    EEServer(UWideString& inName, unsigned long inNetworkAdapter, unsigned long inCurrentCommunicationsTick, unsigned long inCurrentPhysicsTick, bool inAllowNewConnections, bool inAnnounce)
        : NESynchronousServer(ee_gamecpp_server_game_host, ee_gamecpp_server_mm_host, 16, 0x15e, 0x3c, gGamePreferences.mSettings.mMaxPTsPerSecond,
                              gGamePreferences.mSettings.mMinPTsPerSecond, 100.0f / gGamePreferences.mSettings.mPTRateTuningThreshold,
                              gGamePreferences.mSettings.mMaxCTSendInterval, gGamePreferences.mSettings.mCTSendIntervalStepUp,
                              gGamePreferences.mSettings.mCTSendIntervalStepDown, inCurrentCommunicationsTick, inCurrentPhysicsTick, inName,
                              inAllowNewConnections, inAnnounce, inNetworkAdapter)
    {
        ee_gamecpp_server_init(this);
    }
#ifdef __clang__
    // VC6 bound temporaries to the non-const reference parameters above; clang does not. These const overloads
    // forward to them (clang build only; remove once the parameters themselves are const).
    EEServer(const UWideString& inName, unsigned long inNetworkAdapter, unsigned long inCurrentCommunicationsTick,
             unsigned long inCurrentPhysicsTick, bool inAllowNewConnections, bool inAnnounce)
        : EEServer(const_cast<UWideString&>(inName), inNetworkAdapter, inCurrentCommunicationsTick, inCurrentPhysicsTick,
                   inAllowNewConnections, inAnnounce) {}
#endif
    // 0xcaa86 (??_G 0xcaa6a; port: not virtual: gCommunications is deleted by its kind, ee/EECommunications.h): the
    // threads stopped, the locks released
    ~EEServer() { ee_gamecpp_server_drop(this); }

    // Layout from the ctor 0xca90f (the locks are named by its asserts). Other names are provisional.
    TSCriticalSection* mAttemptToRemovePlayerLock;   // +0x208
    TSCriticalSection* mSearchForSlotLock;  // +0x20c
    TSCriticalSection* mFastSelectionLock;  // +0x210 (EEMessage's selection executes hold it)
};
// the locks where gamecpp session_objs.rs ServerObject reads them: after the record (no vtable)
static_assert(sizeof(NESynchronousServer) == 3 * sizeof(void*)
                  && offsetof(EEServer, mAttemptToRemovePlayerLock) == (3 * sizeof(void*) + sizeof(EeServerFields) + 7) / 8 * 8
                  && offsetof(EEServer, mFastSelectionLock) == offsetof(EEServer, mAttemptToRemovePlayerLock) + 2 * sizeof(void*),
              "gamecpp session_objs.rs ServerObject");

#include "ee/EEClient.h"
// Deletes the game's communications by its kind (no vtable: the server's or the client's; NULL: nothing)
inline void EEDeleteCommunications(NESynchronousCommunications* inCommunications)
{
    if (inCommunications != NULL && inCommunications->IsServer())
        delete static_cast<EEServer*>(inCommunications);
    else if (inCommunications != NULL)
        delete static_cast<EEClient*>(inCommunications);
}
// dynamic_cast<EEServer*> by the kind (NULL stays NULL)
inline EEServer* EEServerCast(NESynchronousCommunications* inCommunications)
{
    return inCommunications != NULL && inCommunications->IsServer() ? static_cast<EEServer*>(inCommunications) : NULL;
}

#endif
