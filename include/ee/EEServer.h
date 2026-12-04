// EEServer.h
#ifndef EE_EESERVER_H
#define EE_EESERVER_H
#include "rust/sim/records.h"
#include "rust/game/gamecpp.h"
#include "ee/EEGamePreferences.h"

class EEServer : public NESynchronousServer, public EeServerFields {
public:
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
    EEServer(const UWideString& inName, unsigned long inNetworkAdapter, unsigned long inCurrentCommunicationsTick,
             unsigned long inCurrentPhysicsTick, bool inAllowNewConnections, bool inAnnounce)
        : EEServer(const_cast<UWideString&>(inName), inNetworkAdapter, inCurrentCommunicationsTick, inCurrentPhysicsTick,
                   inAllowNewConnections, inAnnounce) {}
#endif
    ~EEServer() { ee_gamecpp_server_drop(this); }

    TSCriticalSection* mAttemptToRemovePlayerLock;   // +0x208
    TSCriticalSection* mSearchForSlotLock;  // +0x20c
    TSCriticalSection* mFastSelectionLock;  // +0x210 (EEMessage's selection executes hold it)
};
static_assert(sizeof(NESynchronousServer) == 3 * sizeof(void*)
                  && offsetof(EEServer, mAttemptToRemovePlayerLock) == (3 * sizeof(void*) + sizeof(EeServerFields) + 7) / 8 * 8
                  && offsetof(EEServer, mFastSelectionLock) == offsetof(EEServer, mAttemptToRemovePlayerLock) + 2 * sizeof(void*),
              "gamecpp session_objs.rs ServerObject");

#include "ee/EEClient.h"
inline void EEDeleteCommunications(NESynchronousCommunications* inCommunications)
{
    if (inCommunications != NULL && inCommunications->IsServer())
        delete static_cast<EEServer*>(inCommunications);
    else if (inCommunications != NULL)
        delete static_cast<EEClient*>(inCommunications);
}
inline EEServer* EEServerCast(NESynchronousCommunications* inCommunications)
{
    return inCommunications != NULL && inCommunications->IsServer() ? static_cast<EEServer*>(inCommunications) : NULL;
}
#endif
