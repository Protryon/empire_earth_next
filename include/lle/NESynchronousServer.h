#ifndef LLE_NESYNCHRONOUSSERVER_H
#define LLE_NESYNCHRONOUSSERVER_H
#include "lle/NESynchronousCommunications.h"
#include "lle/NEProtocol.h"
#include "rust/game/lle.h"
class LLE_API NESynchronousServer : public NESynchronousCommunications {
public:
    NESynchronousServer(EeNetSvHostFn h, EeNetMmHostFn mm, unsigned char mp, unsigned long dsi, unsigned char ppc, unsigned long maxp, unsigned long minp, float pcf,
                        unsigned long msi, unsigned long sii, unsigned long sid, unsigned long ct, unsigned long pt, UWideString& n, bool anc, bool ann, unsigned long na)
        : NESynchronousCommunications(ct)
        { mServer = ee_net_sv_new_game(this, h, mm, ee_lle_ne_queue_host, mComms, mp, dsi, ppc, maxp, minp, pcf, msi, sii, sid, ct, pt, static_cast<const char*>(n), anc, ann, na); }
protected:
    ~NESynchronousServer() { ee_net_sv_free(mServer); }
public:
    bool GetGameWasPublished() const { return ee_net_sv_get(mServer, EeNetSvGet::GameWasPublished) != 0; }
    void SetSendToSlotForPlayer(unsigned char p, unsigned char s) { ee_net_sv_set_send_to_slot_for_player(mServer, p, s); }
    void StartWaitingForReconnects(unsigned long t) { ee_net_sv_start_waiting_for_reconnects(mServer, (uint32_t)t); }
    void StopPing() { ee_net_sv_set(mServer, EeNetSvSet::Ping, 0); }
    void PauseGame() { ee_net_sv_pause_game(mServer, true); }
    void UnpauseGame() { ee_net_sv_pause_game(mServer, false); }
    void StartThreads() { ee_net_sv_start_threads(mServer); }
};
#endif
