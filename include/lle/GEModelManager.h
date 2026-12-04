// C:\EEX\Low-Level Engine\Graphics Engine\GEModelManager.h (RECONSTRUCTION). Creates, loads (glTF files through an
#ifndef LLE_GEMODELMANAGER_H
#define LLE_GEMODELMANAGER_H
#include <stdint.h>
#include "rust/render/ge.h"   // the manager (ee_ge manobj.rs), its host's EeGeManOp
#include "lle/UString.h"
#include "lle/LLEForward.h"
class LLE_API GEModelManager {
public:
    GEModelManager(FSPath* inPath) { this->mRust = ee_ge_game_modman_new(this, inPath); }
    ~GEModelManager() { ee_ge_modman_free(this->mRust); }
    unsigned long GetMemoryFootprint() { return ee_ge_modman_footprint(this->mRust); }
    GEModel* LoadModel(const UString& inName, const EeGeSharedFrames& inShared = EeGeSharedFrames{NULL, 0})
        { return (GEModel*)ee_ge_modman_load(this->mRust, inName, &inShared); }
    URust<EeGeModelManager> mRust;
};
#endif
