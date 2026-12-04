// EECivilizationManager.h
#ifndef EE_EECIVILIZATIONMANAGER_H
#define EE_EECIVILIZATIONMANAGER_H
#include <stdint.h>   // int32_t/uint32_t: the on-disk fields' fixed widths
#include <vector>
#include "rust/game/screens.h"
#include "rust/sim/tech.h"
#include "ee/EERules.h"   // the constructor binds the rules
class FSFile;

#include "ee/EECivUpgrade.h"   // EECivUpgrade: (category << 16) | level

struct EECivilizationEntry : EeTechCivEntry {
    const char* GetFileName() const { return this->mFileName; }
};

class EECivilizationManager {
public:
    long Load(FSFile* inFile) { return ee_screens_civm_load((uintptr_t)inFile, 0); } // original-backed 0x281514; caller1414a3, FSFile IO proof
    EECivilizationManager() { ee_tech_civ_bind_rules(EEGetRules().RustRules()); }
    bool LookupLevel(EECivUpgrade inUpgrade, float* outValue, float* outBonus)
    {
        return ee_tech_civ_category_level((uint32_t)(unsigned long)(inUpgrade >> kCivUpgradeLevelBits), (uint32_t)(unsigned long)(inUpgrade & kCivUpgradeLevelMask), outValue, outBonus);
    }
};

extern EECivilizationManager gCivilizationManager;
#endif
