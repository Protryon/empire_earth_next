#ifndef LLE_NESYNCHRONOUSCLIENT_H
#define LLE_NESYNCHRONOUSCLIENT_H
#include "lle/NESynchronousCommunications.h"
#include "rust/net/net.h"
#include "rust/game/lle.h"
class LLE_API NESynchronousClient : public NESynchronousCommunications {
public:
    explicit NESynchronousClient(EeNetClHostFn h) { mClient = ee_net_cl_new(this, h, ee_lle_ne_queue_host, mComms, true); }
protected:
    ~NESynchronousClient() { ee_net_cl_free(mClient); }
};
#endif
