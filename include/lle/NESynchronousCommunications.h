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
    URust<EeNetComms> mComms;
    EeNetServer* mServer = NULL;
    EeNetClient* mClient = NULL;
protected:
    ~NESynchronousCommunications() { ee_net_comms_free(mComms); }
};
#endif
