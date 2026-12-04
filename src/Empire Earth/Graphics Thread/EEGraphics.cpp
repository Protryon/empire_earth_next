// The Graphics Thread's remaining C++ entry points, globals, layout registration, and op chain forwarders.
#include <windows.h>
#include <vector>
#include "rust/game/gamecpp.h"
#include "rust/render/dx7.h"
#include "rust/render/gfx.h"
#include "rust/sim/units.h"

#include "lle/LowLevelEngine.h"
#include "lle/GEScreen.h"
#include "lle/GERasterizer.h"
#include "lle/GEViewport.h"
#include "lle/GETexture.h"
#include "lle/GETextureManager.h"
#include "lle/GEPhysicalModel.h"
#include "platform/PlatSim.h"
#include "ee/EEGraphics.h"
#include "ee/EEMouse.h"
#include "ee/EEUnitPicker.h"
#include "ee/EEUnit.h"
#include "ee/EEPlayer.h"
#include "ee/EEGhostUnit.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EEEffectManager.h"
#include "ee/EEMap.h"

// the classes are not standard-layout; offsetof of a non-virtual base's member is the member's place in every object
#if defined(__clang__)
#pragma clang diagnostic ignored "-Winvalid-offsetof"
#endif

// ==== EEGraphics / RTSGraphics ====================================================================================
EEGraphics::EEGraphics(GERasterizer* inRasterizer, unsigned long inScreen, EEMouse* inMouse, UIManager* inUIManager,
                       long inThreadPriority)
{
    ee_rts_graphics_construct(this, inRasterizer, inScreen, inMouse, inUIManager,
                              ee_dx7sc_flag(static_cast<const GEScreen*>(inRasterizer->GetScreen(inScreen))->mDX7, 1), inThreadPriority);
}

EEGraphics::~EEGraphics() { ee_rts_graphics_destruct(this); }

// Win32 Sleep (not PlatSleep): tools/harness/timeshim.c caps frame rate by Sleep's caller return address inside EEGraphics::Main.
unsigned long EEGraphics::Main(void* inGraphics)
{
    ee_rts_graphics_start(inGraphics);
    while (ee_rts_graphics_pass(inGraphics))
#ifdef _WIN32
        Sleep(1);
#else
        PlatSleep(1);
#endif
    return 0;
}

extern "C" unsigned long ee_rtsgcpp_main(void* inGraphics) { return EEGraphics::Main(inGraphics); }

// ==== EEMouse / EEUnitPicker / EEOrbital / EERenderObject =========================================================
long EEMouse::Load(GEScreen* inScreen) { return ee_gamecpp_mo_load(this, inScreen); }
long EEMouse::Release() { return ee_gamecpp_mo_release(this); }

EEUnitPicker gUnitPicker(0x600);
GEViewport gU4E8F08;

EEUnitPicker::EEUnitPicker(unsigned long inCapacity) { ee_gamecpp_pz_construct(this, inCapacity); }
EEUnitPicker::~EEUnitPicker() { ee_gamecpp_pz_destroy(this); }
EEUnit* EEUnitPicker::PickUnit(const GE2DPoint& inPoint, long inPreferResources) { return (EEUnit*)ee_gamecpp_picker_pick(this, &inPoint.mX, inPreferResources, true); }
EEUnit* EEUnitPicker::PickUnitUnreferenced(const GE2DPoint& inPoint, long inPreferResources) { return (EEUnit*)ee_gamecpp_picker_pick(this, &inPoint.mX, inPreferResources, false); }

EEOrbital::EEOrbital(GEModel* inModel) { this->mSpeed = 0.0f; this->mAngle = 0.0f; this->mModel = NULL; ee_gamecpp_ov_orbital_init(this, inModel); }
EEModel* EEGhostUnit::GetModel() { return this->mPlayer->mUnitClassUpgrades[this->mUnitClass->GetUnitType()]->mModel; }

// ==== Op chain forwarders (all Graphics Thread cases are Rust's, gfxops_direct.rs) ================================
int64_t EECore9OpB2(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);
int64_t EECore10OpD(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);
int64_t EERoUnitsOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f) { return EECore10OpD(inOp, p, a, f); }
int64_t EECore9OpA(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f) { return EECore9OpB2(inOp, p, a, f); }

// ==== Effects layout registration and EEEffectManager forwarders ==================================================
#define FW_BASE(D, B) ((uint64_t)(reinterpret_cast<uintptr_t>(static_cast<B*>(reinterpret_cast<D*>((uintptr_t)0x10000))) - 0x10000))
#define FW_GOBJ(m) offsetof(EEGraphicObject, m)
#define FW_PHYSICAL(m) (offsetof(EEComplexUnit, mPhysicalModel) + offsetof(GEPhysicalModel, m))

void EEGfxObjectLayoutRegister()
{
    const EeGfxObjectLayout theLayout = {
        sizeof(EeGfxObjectLayout), FW_BASE(EEGraphicObject, EeDataGraphicObjectFields), FW_GOBJ(mModels), FW_GOBJ(mTextures),
        FW_GOBJ(mTagPoints), FW_GOBJ(mTags), FW_GOBJ(mModel), FW_GOBJ(mDefaultPoint), FW_GOBJ(mTopPoint),
        FW_GOBJ(mTurretParts), FW_GOBJ(mOrbitals), offsetof(EETurretPart, mModel), offsetof(EEOrbital, mModel),
        offsetof(EEOrbital, mSpeed), offsetof(EEOrbital, mAngle), FW_BASE(EEGraphicEffect, EeDataGraphicEffectFields),
        offsetof(EEGraphicEffect, mGraphicObject), FW_PHYSICAL(mScale), FW_PHYSICAL(mFrame), offsetof(EEComplexUnit, mTurretAngles),
        offsetof(EEUnitClassUpgrade, mModel), offsetof(EEGraphicEffect, mLinkedEffect1), FW_GOBJ(mFileName), FW_GOBJ(mTextureName),
        FW_GOBJ(mShadowModelName), FW_GOBJ(mShadowTextureName), FW_GOBJ(mModelNames), FW_GOBJ(mTextureNames), FW_GOBJ(mTexture),
        FW_GOBJ(mShadowModel), FW_GOBJ(mShadowTexture), FW_GOBJ(mSounds1), FW_GOBJ(mSounds2), FW_GOBJ(mBar),
        FW_BASE(EEGraphicObject, EeDataMediaUse), offsetof(EEGraphicEffect, mNumLoads), offsetof(EEUnitClassUpgrade, mName)};
    ee_gamecpp_fw_register(&theLayout);
}

namespace {
const bool kRegistered = (EEGfxObjectLayoutRegister(), true);
}

long EEEffectManager::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_gamecpp_fw_load(this->mRust, &inFile, inMajorVersion, inMinorVersion); }
long EEEffectManager::Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_gamecpp_fw_save(this->mRust, &outFile, inMajorVersion, inMinorVersion); }
long EEEffectManager::CreateUnitEffect(EEUnit* inUnit, EEGraphicEffect* inEffect, EEEffectHandle* outHandle, bool inKeepsUnit, long inTagPoint, long inGoalIndex) { return ee_gamecpp_fw_unit_effect(this->mRust, inUnit, inEffect, reinterpret_cast<uint32_t*>(outHandle), inKeepsUnit, inTagPoint, inGoalIndex); }
long EEEffectManager::CreateEffectBetweenUnits(EEUnit* inFrom, EEUnit* inTo, EEGraphicEffect* inEffect, EEEffectHandle* outHandle) { return ee_gamecpp_fw_between_units(this->mRust, inFrom, inTo, inEffect, reinterpret_cast<uint32_t*>(outHandle)); }
long EEEffectManager::CreateEffect(EEUnit* inUnit, const GE3DPoint& inLocation, EEGraphicEffect* inEffect, EEEffectHandle* outHandle, long inGoalIndex) { return ee_gamecpp_fw_unit_to_point(this->mRust, inUnit, reinterpret_cast<const EeGe3DPoint*>(&inLocation), inEffect, reinterpret_cast<uint32_t*>(outHandle), inGoalIndex); }
long EEEffectManager::CreatePlacedEffect(const GE3DPoint& inLocation, EEGraphicEffect* inEffect, EEEffectHandle* outHandle) { return ee_gamecpp_fw_placed(this->mRust, reinterpret_cast<const EeGe3DPoint*>(&inLocation), inEffect, reinterpret_cast<uint32_t*>(outHandle)); }
long EEEffectManager::CreateWeatherEffect(const std::vector<EETileCoordinate>& inTiles, EEGraphicEffect* inEffect, EEEffectHandle* outHandle) { return ee_gamecpp_fw_weather(this->mRust, reinterpret_cast<const long*>(inTiles.data()), inTiles.size(), inEffect, reinterpret_cast<uint32_t*>(outHandle)); }

// ==== Layout checks ===============================================================================================
static_assert(offsetof(EEScreenCapture, mIsPostGame) == 3 * sizeof(void*), "render_to.rs ScreenCapture");
static_assert(sizeof(EEMouse) == sizeof(EeRtsMouseFields), "ge_direct.rs: EEMouse is its record alone");
static_assert(offsetof(EEGhostUnit, mTransformation) == sizeof(EeUnitsGhostFields), "render_object.rs reads it there");
static_assert(offsetof(GETextureDescription, mIs3DRenderable) == 4 * sizeof(long)
              && offsetof(GETextureDescription, mUseTexturePack) == 4 * sizeof(long) + 4, "render_object.rs TextureDescription");
static_assert(sizeof(GE2DPoint) == sizeof(EeGe2DPoint) && sizeof(GE3DPoint) == sizeof(EeGe3DPoint) &&
              sizeof(GERectangle) == sizeof(EeGeRectangle) && sizeof(GETransformation) == sizeof(EeGeTransformation) &&
              sizeof(GEViewport) == sizeof(EeGeViewport) && sizeof(GEColor) == sizeof(EeGfxColor) &&
              sizeof(GE3DPlane) == sizeof(EeGe3DPlane) && sizeof(GEVector) == sizeof(EeGeVector) &&
              sizeof(GEVideoMode) == sizeof(EeRtsVideoMode) && sizeof(GESurfaceDescription) == sizeof(EeGeSurfaceDescription) &&
              sizeof(EETileCoordinate) == 2 * sizeof(long) && sizeof(GESurfaceDescription) == 9 * sizeof(unsigned long), "GE mirrors");
static_assert(sizeof(EEUnitPickerEntry) == sizeof(EeGfxPickEntry) && offsetof(EEUnitPickerEntry, mUnitID) == offsetof(EeGfxPickEntry, unit_id), "EEUnitPickerEntry");
static_assert(offsetof(EEUnitPicker, mViewport) == 0 &&
              offsetof(EEUnitPicker, mLock) == (sizeof(GEViewport) + sizeof(void*) - 1) / sizeof(void*) * sizeof(void*) &&
              offsetof(EEUnitPicker, mCount) == offsetof(EEUnitPicker, mLock) + 2 * sizeof(void*) + sizeof(long) &&
              offsetof(EEUnitPicker, mOrthographic) == offsetof(EEUnitPicker, mCount) + 2 * sizeof(long), "PickerFields");
static_assert(sizeof(std::vector<EETurretPart*>) == 3 * sizeof(void*), "fx_world.rs: a vector is three words");
static_assert(offsetof(EEGraphicEffect, mLinkedEffect3) == offsetof(EEGraphicEffect, mLinkedEffect1) + 2 * sizeof(void*), "the links in order");
static_assert(offsetof(EETile, mDoppelgangers) + sizeof(std::vector<EEDoppelganger*>) == sizeof(EETile), "map.rs tile_doppelgangers");
static_assert(sizeof(EEEffectHandle) == sizeof(uint32_t) && sizeof(U2DPoint<long>) == 2 * sizeof(long), "fx_world.rs: the handles and tiles");
