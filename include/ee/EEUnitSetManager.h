// EEUnitSetManager.h
#ifndef EE_EEUNITSETMANAGER_H
#define EE_EEUNITSETMANAGER_H
#include "rust/sim/app.h"

class EEUnitSetManager {
public:
    EEUnitSetManager() {}
    ~EEUnitSetManager() { ee_unit_sets_clear(); }
};

extern EEUnitSetManager gUnitSetManager;
#endif
