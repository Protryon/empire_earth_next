#ifndef LLE_NESYNCHRONOUSCLIENT_H
#define LLE_NESYNCHRONOUSCLIENT_H
#include "lle/NESynchronousCommunications.h"
#include "lle/NEProtocol.h"
#include "rust/net/net.h"
#include "rust/game/lle.h"
class LLE_API NESynchronousClient : public NESynchronousCommunications {
public:
    explicit NESynchronousClient(EeNetClHostFn h) { mClient = ee_net_cl_new(this, h, ee_lle_ne_queue_host, mComms, true); }
protected:
    ~NESynchronousClient() { ee_net_cl_free(mClient); }
public:
    unsigned long GetDetectedGameCount() const { return ee_net_cl_detected_game_count(mClient); }
    void SendStartConnectMessage(NEMessage* m) { ee_net_cl_send_start_connect_message(mClient, m); }
    void SetMaxNumConnectionTrys(unsigned long m) { ee_net_cl_set_max_num_connection_trys(mClient, (uint32_t)m); }
    void SetMySendToSlot(unsigned char s) { ee_net_cl_set_my_send_to_slot(mClient, s); }
    long Connect(const UString& n, const UString& h, const UWideString& a) { return ee_net_cl_connect_text(mClient, n, h, a); }
    long GetDetectedGame(unsigned long i, UString& n, UString& h, UWideString& a)
        { EeNetClSinks s = {NEProtocol::SetTo<UString>, &n, NEProtocol::SetTo<UString>, &h, NEProtocol::SetTo<UWideString>, &a}; return ee_net_cl_detected_game(mClient, (uint32_t)i, &s); }
    void StartThreads() { ee_net_cl_start_threads(mClient); }
};
#endif
