// EEAIContinentManager.h: gContinentManager (backed by Rust ee_sim::astar::cm).
#ifndef EE_EEAICONTINENTMANAGER_H
#define EE_EEAICONTINENTMANAGER_H
#include "rust/sim/records.h"
#include "rust/sim/astar.h"

class EEAIContinentManager;
extern EEAIContinentManager gContinentManager;

class EEAIContinentManager {
public:
    EEAIContinentManager() { ee_astar_cm_init(&this->mRecord); ee_astar_world_view_set_manager(&this->mRecord); }
    ~EEAIContinentManager() { ee_astar_cm_destroy(&gContinentManager.mRecord, &this->mRecord); }
    EeAStarCmRecord mRecord;
};
#endif
