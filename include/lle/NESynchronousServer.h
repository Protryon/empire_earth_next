// C:\EEX\Low-Level Engine\Network Engine\NESynchronousServer.h (RECONSTRUCTION). Whole in Rust (ee_net server.rs).
#ifndef LLE_NESYNCHRONOUSSERVER_H
#define LLE_NESYNCHRONOUSSERVER_H
#include "lle/NESynchronousCommunications.h"
#include "lle/NEProtocol.h"
#include "rust/game/lle.h"
class LLE_API NESynchronousServer : public NESynchronousCommunications {
public:
    NESynchronousServer(EeNetSvHostFn inHost, EeNetMmHostFn inMessageManagerHost, unsigned char inMaxPlayers, unsigned long inDefaultSendInterval, unsigned char inPTsPerCT, unsigned long inMaxPhysicsTicksPerSecond,
                        unsigned long inMinPhysicsTicksPerSecond, float inPhysicsTickCostFactor, unsigned long inMaxSendInterval, unsigned long inSendIntervalIncrement, unsigned long inSendIntervalDecrement,
                        unsigned long inCurrentCommunicationsTick, unsigned long inCurrentPhysicsTick,
                        UWideString& inName, bool inAllowNewConnections, bool inAnnounce, unsigned long inNetworkAdapter)
        : NESynchronousCommunications(inCurrentCommunicationsTick)
    {
        this->mServer = ee_net_sv_new_game(this, inHost, inMessageManagerHost, ee_lle_ne_queue_host, this->mComms,
                                           inMaxPlayers, inDefaultSendInterval, inPTsPerCT, inMaxPhysicsTicksPerSecond,
                                           inMinPhysicsTicksPerSecond, inPhysicsTickCostFactor, inMaxSendInterval,
                                           inSendIntervalIncrement, inSendIntervalDecrement, inCurrentCommunicationsTick,
                                           inCurrentPhysicsTick, static_cast<const char*>(inName), inAllowNewConnections,
                                           inAnnounce, inNetworkAdapter);
    }
protected:
    ~NESynchronousServer() { ee_net_sv_free(this->mServer); }
public:
    bool GetGameWasPublished() const { return ee_net_sv_get(this->mServer, EeNetSvGet::GameWasPublished) != 0; }
    void SetSendToSlotForPlayer(unsigned char inPlayer, unsigned char inSlot) { ee_net_sv_set_send_to_slot_for_player(this->mServer, inPlayer, inSlot); }
    void StartWaitingForReconnects(unsigned long inTime) { ee_net_sv_start_waiting_for_reconnects(this->mServer, (uint32_t)inTime); }
    void StopPing() { ee_net_sv_set(this->mServer, EeNetSvSet::Ping, 0); }
    void PauseGame() { ee_net_sv_pause_game(this->mServer, true); }
    void UnpauseGame() { ee_net_sv_pause_game(this->mServer, false); }
    void StartThreads() { ee_net_sv_start_threads(this->mServer); }
};
#endif
