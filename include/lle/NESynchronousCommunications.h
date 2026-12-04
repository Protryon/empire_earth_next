// C:\EEX\Low-Level Engine\Network Engine\NESynchronousCommunications.h (RECONSTRUCTION). Whole in Rust (ee_net comms.rs).
#ifndef LLE_NESYNCHRONOUSCOMMUNICATIONS_H
#define LLE_NESYNCHRONOUSCOMMUNICATIONS_H
#include "rust/net/msgid.h"
#include <stddef.h>
#include <stdint.h>
#include "rust/net/net.h"
#include "lle/LLEForward.h"
class LLE_API NESynchronousCommunications {
public:
    NESynchronousCommunications(unsigned long inNumberOfCTsProcessedInPhysics = 0)
        : mComms(ee_net_comms_new((uint32_t)inNumberOfCTsProcessedInPhysics)) {}
    bool IsServer() const { return this->mServer != NULL; }
    long ProcessLocalUserInput(NEMessage* inMessage, unsigned char inPlayer)
    {
        return this->mServer ? ee_net_sv_process_local_user_input(this->mServer, inMessage, inPlayer)
                             : ee_net_cl_process_user_input(this->mClient, inMessage, inPlayer, false);
    }
    long SearchForGame(bool inStart)
    {
        return this->mServer ? ee_net_sv_search_for_game(this->mServer, inStart)
                             : ee_net_cl_search_for_game(this->mClient, inStart);
    }
    unsigned long GetNumberOfCTsProcessedInPhysics() { return ee_net_comms_get(this->mComms, EeNetCommsField::CtsProcessed); }
    URust<EeNetComms> mComms;
    EeNetServer* mServer = NULL;
    EeNetClient* mClient = NULL;
protected:
    ~NESynchronousCommunications() { ee_net_comms_free(this->mComms); }
};
#endif
