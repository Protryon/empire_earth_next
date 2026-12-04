// EECivilizationManager.h
#ifndef EE_EECIVILIZATIONMANAGER_H
#define EE_EECIVILIZATIONMANAGER_H
#include "rust/sim/tech.h"
#include "rust/data/ffi.h"
#include "ee/EECivUpgrade.h"

struct EECivilizationEntry : EeTechCivEntry {
    const char* GetFileName() const { return this->mFileName; }
};

class EECivilizationManager {
public:
    EECivilizationManager() { ee_tech_civ_bind_rules(ee_data_rules_game()); }
};

extern EECivilizationManager gCivilizationManager;
#endif
