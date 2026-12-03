// C:\EEX\Low-Level Engine\Network Engine\NESynchronousClient.h (RECONSTRUCTION; NESynchronousClient.cpp 0x45c00..0x47301).
// The lock-step multiplayer client: a main thread (connect retries, outgoing/incoming message dispatch) and a receive
// thread over one NEConnection, plus an xfer connection for file transfer; messages pass through the lag/loss
// simulator and the record/playback stage. The game's host answers the callbacks (ee_game gamecpp session_objs.rs).
// Whole in Rust (ee_net client.rs; PORT_LEARNINGS "LLE Network Engine, round 3"): the class keeps the type callers
// hold and one-line forwarders; the original is tests/net/orig_c (the golden's reference).
#ifndef LLE_NESYNCHRONOUSCLIENT_H
#define LLE_NESYNCHRONOUSCLIENT_H

#include "lle/NESynchronousCommunications.h"
#include "lle/NEProtocol.h"
#include "rust/net/net.h"
#include "rust/game/lle.h"   // the engine's calls out (ee_game lle nemsg.rs)


class LLE_API NESynchronousClient : public NESynchronousCommunications {
public:
    // inHost: the game's (ee_gamecpp_client_game_host); the client calls the protocol itself (ee_net ffi_protocol.rs)
    explicit NESynchronousClient(EeNetClHostFn inHost) { this->mClient = ee_net_cl_new(this, inHost, ee_lle_ne_queue_host, this->mComms, true); }
protected:
    // (not virtual: the game deletes its communications by kind, ee/EECommunications.h)
    ~NESynchronousClient() { ee_net_cl_free(this->mClient); }

public:

    NEConnection* GetConnection() const { return static_cast<NEConnection*>(ee_net_cl_connection(this->mClient)); }
    unsigned long GetDetectedGameCount() const { return ee_net_cl_detected_game_count(this->mClient); }
    unsigned char GetMySendToSlot() const { return ee_net_cl_my_send_to_slot(this->mClient); }
    unsigned long GetNumConnectionTrys() const { return ee_net_cl_num_connection_trys(this->mClient); }
    void SendStartConnectMessage(NEMessage* inMessage) { ee_net_cl_send_start_connect_message(this->mClient, inMessage); }
    void SetMaxNumConnectionTrys(unsigned long inMax) { ee_net_cl_set_max_num_connection_trys(this->mClient, (uint32_t)inMax); }
    void SetMySendToSlot(unsigned char inSlot) { ee_net_cl_set_my_send_to_slot(this->mClient, inSlot); }

    long Connect(const UString& inName, const UString& inHost, const UWideString& inAddress)
        { return ee_net_cl_connect_text(this->mClient, inName, inHost, inAddress); }
    long Disconnect() { return ee_net_cl_disconnect(this->mClient); }
    long GetDetectedGame(unsigned long inIndex, UString& outName, UString& outHost, UWideString& outAddress)
    {
        EeNetClSinks theSinks = {NEProtocol::SetTo<UString>, &outName, NEProtocol::SetTo<UString>, &outHost,
                                 NEProtocol::SetTo<UWideString>, &outAddress};
        return ee_net_cl_detected_game(this->mClient, (uint32_t)inIndex, &theSinks);
    }

    // (the original's vtable 0x98994 slots 9..22: StartThreads/StopThreads, then the game's callbacks)
    void StartThreads() { ee_net_cl_start_threads(this->mClient); }
    // (the client's calls out, ee_net's EeNetClOp: the game's host, ee_game gamecpp session_objs.rs
    // ee_gamecpp_client_game_host, answers the game's (the original's pure virtuals, slots +0x24..+0x58), then
    // ee_game lle nemsg.rs the engine's)
};

#endif
