// C:\EEX\Low-Level Engine\Network Engine\NESynchronousClient.h (RECONSTRUCTION). Whole in Rust (ee_net client.rs).
#ifndef LLE_NESYNCHRONOUSCLIENT_H
#define LLE_NESYNCHRONOUSCLIENT_H

#include "lle/NESynchronousCommunications.h"
#include "lle/NEProtocol.h"
#include "rust/net/net.h"
#include "rust/game/lle.h"

class LLE_API NESynchronousClient : public NESynchronousCommunications {
public:
    explicit NESynchronousClient(EeNetClHostFn inHost) { this->mClient = ee_net_cl_new(this, inHost, ee_lle_ne_queue_host, this->mComms, true); }
protected:
    ~NESynchronousClient() { ee_net_cl_free(this->mClient); }

public:
    NEConnection* GetConnection() const { return static_cast<NEConnection*>(ee_net_cl_connection(this->mClient)); }
    unsigned long GetDetectedGameCount() const { return ee_net_cl_detected_game_count(this->mClient); }
    void SendStartConnectMessage(NEMessage* inMessage) { ee_net_cl_send_start_connect_message(this->mClient, inMessage); }
    void SetMaxNumConnectionTrys(unsigned long inMax) { ee_net_cl_set_max_num_connection_trys(this->mClient, (uint32_t)inMax); }
    void SetMySendToSlot(unsigned char inSlot) { ee_net_cl_set_my_send_to_slot(this->mClient, inSlot); }
    long Connect(const UString& inName, const UString& inHost, const UWideString& inAddress)
        { return ee_net_cl_connect_text(this->mClient, inName, inHost, inAddress); }
    long GetDetectedGame(unsigned long inIndex, UString& outName, UString& outHost, UWideString& outAddress)
    {
        EeNetClSinks theSinks = {NEProtocol::SetTo<UString>, &outName, NEProtocol::SetTo<UString>, &outHost,
                                 NEProtocol::SetTo<UWideString>, &outAddress};
        return ee_net_cl_detected_game(this->mClient, (uint32_t)inIndex, &theSinks);
    }
    void StartThreads() { ee_net_cl_start_threads(this->mClient); }
};

#endif
