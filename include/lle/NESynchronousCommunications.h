#ifndef LLE_NESYNCHRONOUSCOMMUNICATIONS_H
#define LLE_NESYNCHRONOUSCOMMUNICATIONS_H
#include <stddef.h>
#include <stdint.h>
#include "rust/net/msgid.h"
#include "rust/net/net.h"
#include "lle/LLEForward.h"
class LLE_API NESynchronousCommunications {
public:
    NESynchronousCommunications(unsigned long cts = 0) : mComms(ee_net_comms_new((uint32_t)cts)) {}
    bool IsServer() const { return mServer != NULL; }
    long ProcessLocalUserInput(NEMessage* m, unsigned char p) { return mServer ? ee_net_sv_process_local_user_input(mServer, m, p) : ee_net_cl_process_user_input(mClient, m, p, false); }
    long SearchForGame(bool s) { return mServer ? ee_net_sv_search_for_game(mServer, s) : ee_net_cl_search_for_game(mClient, s); }
    unsigned long GetNumberOfCTsProcessedInPhysics() { return ee_net_comms_get(mComms, EeNetCommsField::CtsProcessed); }
    URust<EeNetComms> mComms;
    EeNetServer* mServer = NULL;
    EeNetClient* mClient = NULL;
protected:
    ~NESynchronousCommunications() { ee_net_comms_free(mComms); }
};
#endif
