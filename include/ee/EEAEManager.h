// EEAEManager.h
#ifndef EE_EEAEMANAGER_H
#define EE_EEAEMANAGER_H
#include "ee/EEAreaEffect.h"

class EEAEManager : public EeAreaEffectManagerFields {
public:
    EEAEManager() : EeAreaEffectManagerFields() {}
    ~EEAEManager() { ee_screens_aem_destroy(this); }
};
extern EEAEManager gAEManager;
#endif
