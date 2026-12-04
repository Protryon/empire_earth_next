// C:\EEX\Empire Earth\Graphics Thread\EEEffectManager.h (RECONSTRUCTION; file name inferred). The graphics
// thread's effects (vtable 0x4411c0; EEEffectManager.cpp 0x1054ec..0x107616 and EEGraphicalGoalManager.cpp
// 0x107616..0x10972b): since the graphics + LLE cluster's second round a Rust object (ee_gfx ffi_manager.rs: the
// effects by handle, the list, the destruction queue, the goal markers, the entry points' plans and registrations,
// Load, Save, RepairPointers, Update and its TEST ONLY captures). This class is its shell: the saves' object (no vtable
// since game core round 24: EEPTPRestorable<EEEffectManager> calls Load and Save by type, gamecpp state.rs repairs
// its pointers through mRust), and the effects' one entry point for the game's other code (the Create methods build the entry's
// arguments; ee_gfx effect_ctor.rs's constructors make the effect). The game holds one through `gEffectManager`.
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
    ~EEEffectManager() { ee_gfx_manager_free(this->mRust); }   // every effect released, then the markers
    // the effects' file over inFile (gamecpp fx_world.rs; EEEffectHost.cpp)
    long Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile);
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile);
    EEEffect* GetEffect(EEEffectHandle inHandle)   // 0 if none
        { return reinterpret_cast<EEEffect*>(ee_gfx_manager_find(this->mRust, inHandle.mValue)); }

    // The entry points (each returns 10 for a kind it does not make or one without the living units it needs, else
    // the set-up's result; outHandle, when given, gets the new effect's handle): on a unit (inKeepsUnit: the light
    // glow's; inTagPoint: the particle emitter's; inGoalIndex: the command confirmation's goal queue)
    long CreateUnitEffect(EEUnit* inUnit, EEGraphicEffect* inEffect, EEEffectHandle* outHandle, bool inKeepsUnit, long inTagPoint, long inGoalIndex);
    // from a unit to a unit (muzzle blast, winter breath, tracers, shells, projectile, tracer beam)
    long CreateEffectBetweenUnits(EEUnit* inFrom, EEUnit* inTo, EEGraphicEffect* inEffect, EEEffectHandle* outHandle);
    // from a unit to a point (muzzle blast, projectile, citizen beam, tracer beam, confirmation, pulse cannon ball)
    long CreateEffect(EEUnit* inUnit, const GE3DPoint& inLocation, EEGraphicEffect* inEffect, EEEffectHandle* outHandle, long inGoalIndex);
    long CreatePlacedEffect(const GE3DPoint& inLocation, EEGraphicEffect* inEffect, EEEffectHandle* outHandle);
    // rain or snow over a set of tiles (other kinds: nothing, 0). The entry points' arguments: gamecpp fx_world.rs
    // (EEEffectHost.cpp)
    long CreateWeatherEffect(const std::vector<EETileCoordinate>& inTiles, EEGraphicEffect* inEffect, EEEffectHandle* outHandle);

    EeGfxEffectManager* mRust;
};

#endif
