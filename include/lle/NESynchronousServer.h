#ifndef LLE_NESYNCHRONOUSSERVER_H
#define LLE_NESYNCHRONOUSSERVER_H
#include "lle/NESynchronousCommunications.h"
#include "rust/game/lle.h"
class LLE_API NESynchronousServer : public NESynchronousCommunications {
public:
    NESynchronousServer(EeNetSvHostFn h, EeNetMmHostFn mm, unsigned char mp, unsigned long dsi, unsigned char ppc, unsigned long maxp, unsigned long minp, float pcf,
                        unsigned long msi, unsigned long sii, unsigned long sid, unsigned long ct, unsigned long pt, UWideString& n, bool anc, bool ann, unsigned long na)
        : NESynchronousCommunications(ct)
        { mServer = ee_net_sv_new_game(this, h, mm, ee_lle_ne_queue_host, mComms, mp, dsi, ppc, maxp, minp, pcf, msi, sii, sid, ct, pt, static_cast<const char*>(n), anc, ann, na); }
protected:
    ~NESynchronousServer() { ee_net_sv_free(mServer); }
};
#endif
