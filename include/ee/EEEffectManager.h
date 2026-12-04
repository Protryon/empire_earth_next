// EEEffectManager.h: EEEffect and EEEffectManager (backed by Rust ee_render::gfx).
#ifndef EE_EEEFFECTMANAGER_H
#define EE_EEEFFECTMANAGER_H
#include <stdint.h>
#include <vector>
#include "lle/LLEForward.h"
#include "rust/game/records.h"
#include "rust/render/gfx.h"
#include "rust/sim/records.h"

class EEGraphicEffect; class EEGraphicObject; class EEUnit; class GEModel; class SESMInstanceNode;
typedef U2DPoint<long> EETileCoordinate;

class EEEffect {
public:
    EEEffect() = delete;
    EeGfxEffectRecord* mRecord;
    EEUnit* mUnit;
    EEGraphicEffect* mGraphicEffect;
    GEModel* mModel;
    EEGraphicObject* mGraphicObject;
    EEGraphicObject* mUnitModel;
    SESMInstanceNode* mSound;
    SESMInstanceNode* mRumble;
    EEUnit* mTarget;
    GEModel* mVolcanoModel;
    EEUnit* mFromUnit;
    EEUnit* mToUnit;
    uint32_t mReferences;
    bool mUnitIsSavedID;
    bool mIs2D;
};
static_assert(sizeof(EEEffect) == sizeof(EeGfxEffectHead) && sizeof(EEEffectHandle) == sizeof(uint32_t), "EeGfxEffectHead");

class EEEffectManager {
public:
    EEEffectManager() : mRust(ee_gfx_manager_new()) {}
    ~EEEffectManager() { ee_gfx_manager_free(this->mRust); }
    long Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile);
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile);
    long CreateUnitEffect(EEUnit* inUnit, EEGraphicEffect* inEffect, EEEffectHandle* outHandle, bool inKeepsUnit, long inTagPoint, long inGoalIndex);
    long CreateEffectBetweenUnits(EEUnit* inFrom, EEUnit* inTo, EEGraphicEffect* inEffect, EEEffectHandle* outHandle);
    long CreateEffect(EEUnit* inUnit, const GE3DPoint& inLocation, EEGraphicEffect* inEffect, EEEffectHandle* outHandle, long inGoalIndex);
    long CreatePlacedEffect(const GE3DPoint& inLocation, EEGraphicEffect* inEffect, EEEffectHandle* outHandle);
    long CreateWeatherEffect(const std::vector<EETileCoordinate>& inTiles, EEGraphicEffect* inEffect, EEEffectHandle* outHandle);
    EeGfxEffectManager* mRust;
};
#endif
