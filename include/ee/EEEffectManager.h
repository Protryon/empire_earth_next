// EEEffectManager.h: EEEffect and EEEffectManager (backed by Rust ee_render::gfx).
#ifndef EE_EEEFFECTMANAGER_H
#define EE_EEEFFECTMANAGER_H

#include <stdint.h>
#include <vector>
#include "lle/LLEForward.h"
#include "rust/game/records.h"
#include "rust/render/gfx.h"
#include "rust/sim/records.h"

class EEGraphicEffect;
class EEGraphicObject;
class EEUnit;
class GEModel;
class SESMInstanceNode;
typedef U2DPoint<long> EETileCoordinate;

inline bool operator==(const EEEffectHandle& inA, const EEEffectHandle& inB) { return inA.mValue == inB.mValue; }
inline bool operator!=(const EEEffectHandle& inA, const EEEffectHandle& inB) { return inA.mValue != inB.mValue; }

SESMInstanceNode* PlayAnimationSound(const GE3DPoint& inLocation, EEGraphicObject* inGraphicObject, long inAnimation,
                           SESMInstanceNode* inSound, unsigned long inFrame, bool inStart);

class EEEffect {
public:
    EEEffect() = delete;
    EEEffect(const EEEffect&) = delete;
    EEEffect& operator=(const EEEffect&) = delete;

    void Reference() { ee_gfx_effect_reference(this->Head()); }
    void Release() { ee_gfx_effect_release(this->Head()); }
    long GetKind() const { return this->mRecord->kind; }
    EEEffectHandle GetHandle() const { return EEEffectHandle{this->mRecord->handle}; }
    unsigned long GetTileCount() const { return ee_gfx_storm_tile_count(this->mRecord); }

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

private:
    EeGfxEffectHead* Head() { return reinterpret_cast<EeGfxEffectHead*>(this); }
};
static_assert(sizeof(EEEffect) == sizeof(EeGfxEffectHead), "ee_gfx effect_obj.rs EeGfxEffectHead");
static_assert(sizeof(EEEffectHandle) == sizeof(uint32_t), "an effect handle is the record's u32");

class EEEffectManager {
public:
    EEEffectManager() : mRust(ee_gfx_manager_new()) {}
    EEEffectManager(const EEEffectManager&) = delete;
    EEEffectManager& operator=(const EEEffectManager&) = delete;
    ~EEEffectManager() { ee_gfx_manager_free(this->mRust); }
    long Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile);
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile);
    EEEffect* GetEffect(EEEffectHandle inHandle)
        { return reinterpret_cast<EEEffect*>(ee_gfx_manager_find(this->mRust, inHandle.mValue)); }

    long CreateUnitEffect(EEUnit* inUnit, EEGraphicEffect* inEffect, EEEffectHandle* outHandle, bool inKeepsUnit, long inTagPoint, long inGoalIndex);
    long CreateEffectBetweenUnits(EEUnit* inFrom, EEUnit* inTo, EEGraphicEffect* inEffect, EEEffectHandle* outHandle);
    long CreateEffect(EEUnit* inUnit, const GE3DPoint& inLocation, EEGraphicEffect* inEffect, EEEffectHandle* outHandle, long inGoalIndex);
    long CreatePlacedEffect(const GE3DPoint& inLocation, EEGraphicEffect* inEffect, EEEffectHandle* outHandle);
    long CreateWeatherEffect(const std::vector<EETileCoordinate>& inTiles, EEGraphicEffect* inEffect, EEEffectHandle* outHandle);

    EeGfxEffectManager* mRust;
};

#endif
