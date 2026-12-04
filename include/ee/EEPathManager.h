// EEPathManager.h: gPathManager (backed by Rust ee_sim::astar::pm).
#ifndef EE_EEPATHMANAGER_H
#define EE_EEPATHMANAGER_H
#include "rust/sim/astar.h"
#include "rust/game/path_host.h"
struct EePathManager;

class EEPathManager {
public:
    EEPathManager() : mRust(ee_path_manager_new(ee_game_path_host, this)), mLC8(5) {}
    ~EEPathManager() { this->mRust = ee_path_manager_destroy(this->mRust); }
    EePathManager* mRust;
    long mLC8;
};

extern EEPathManager gPathManager;
#endif
