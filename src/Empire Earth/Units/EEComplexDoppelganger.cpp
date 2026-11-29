// C:\EEX\Empire Earth\Units\EEComplexDoppelganger.cpp (file name inferred: no __FILE__; the class name). A complex
// unit's doppelganger (what another player last saw of it), then EEComplexUnit's Load/FinishLoad/RepairPointers/Save
// (0x1f2452..0x1f5180; the std template COMDATs close the unit at 0x1f5180..0x1f57d3). 0x1f1f19..0x1f57d3 (after
// EEActiveGroup.cpp; EEComplexUnit.cpp follows).
#include <memory>
#include <windows.h>
#include <stdio.h>

#include "lle/LowLevelEngine.h"
#include "lle/GETerrainMesh.h"
#include "lle/GEModel.h"

#include "ee/EESaveGameFiles.h"
#include "ee/EmpireEarth.h"
#include "ee/EEPlayer.h"
#include "ee/EEUnit.h"
#include "ee/EEMap.h"
#include "ee/RTSWorld.h"
#include "ee/EEWorld.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEComplexDoppelganger.h"
#include "ee/EEDoppelgangerManager.h"
#include "ee/EEDataPreLoading.h"
#include <string.h>
#include <math.h>
#include <algorithm>
#include "lle/U2DSparseArray.h"
#include "ee/EEAIArea.h"
#include "ee/EEHerd.h"
#include "ee/EEUnitBehavior.h"
#include "ee/EEPathManager.h"
#include "ee/EEUGRust.h"
#include <typeinfo>
#include "rust/game/gamecpp.h"   // the game state's restorables (gamecpp state.rs)
#include "ee/EEMiniMap.h"
#include "ee/EECombatGoals.h"
#include "rust/sim/units.h"


// RepairPointers's locals (the cargo and research kept, the new turret angles)
static float* sRepairTurrets;

template <class T> static T* EEDopObject(uint64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }

template <class T> static uint64_t EEDopHandle(T* inObject) { return (uint64_t)(uintptr_t)inObject; }


// The C++ of EEComplexUnit::RepairPointers's Rust body (ee_units dop_repair.rs; EE_UNITS_DOP_*): one statement of the
// original each, in its order; inA an object, inB and inC values
extern "C" int64_t ee_units_dop_host(int32_t inOp, void* inUnit, uint64_t inA, int64_t inB, int64_t inC)
{
    EEComplexUnit* theUnit = static_cast<EEComplexUnit*>(inUnit);
    EEUnitGoal* theGoal = EEDopObject<EEUnitGoal>(inA);
    EEComplexUnit* theOther = EEDopObject<EEComplexUnit>(inA);
    EEComplexDoppelganger* theDop = static_cast<EEComplexDoppelganger*>(inUnit);
    FSFile* theFile = EEDopObject<FSFile>(inA);
    EEUnit* theSeen = EEDopObject<EEUnit>(inA);
    switch (inOp) {
    case EE_UNITS_DOP_BASE_REPAIR: return theUnit->EEUnit::RepairPointers((unsigned long)inB, (unsigned long)inC);
    case EE_UNITS_DOP_GOAL_REPAIR: return theGoal->RepairPointers((unsigned long)inB, (unsigned long)inC);
    case EE_UNITS_DOP_LOCATION_AUTO: return EELocationGoalCast(theGoal)->GetIsAutoWaypoint() == true;
    case EE_UNITS_DOP_BUILD_TECH: return (long)static_cast<EEUGRust*>(theGoal)->Field(EE_UNITS_GOAL_BUILD_FIELDS, 1);
    case EE_UNITS_DOP_IS_LAND_BUILDING: return theUnit->GetUnitClass()->IsLandBuilding();
    case EE_UNITS_DOP_FIND_LOADED_GHOST: return EEDopHandle(EEFindLoadedGhost((unsigned long)inB));
    case EE_UNITS_DOP_MODEL_PARTS: return (int64_t)theUnit->GetModel()->GetNumParts();
    case EE_UNITS_DOP_SCRATCH_TURRETS_NEW: sRepairTurrets = inB == 0 ? NULL : new float[(size_t)inB]; return 0;
    case EE_UNITS_DOP_SCRATCH_TURRET_SET: sRepairTurrets[(size_t)inB] = UBitsFloat((uint32_t)(inC)); return 0;
    case EE_UNITS_DOP_TURRETS_DELETE: delete[] theUnit->mTurretAngles; return 0;
    case EE_UNITS_DOP_TURRETS_ASSIGN: theUnit->mTurretAngles = sRepairTurrets; return 0;
    case EE_UNITS_DOP_PAST_LAST_FRAME: return theUnit->GetStats()->mModel->mLastFrames[theUnit->mAnimation] <= theUnit->mPhysicalModel.GetFrame();
    case EE_UNITS_DOP_RESTART_ANIMATION: ee_units_cu_small(EE_UNITS_CU_S_DO_SET_ANIMATION_FRAME, theUnit, NULL, (int64_t)(theUnit->mStats->mModel->mStartFrames[theUnit->mAnimation])); return 0;
    case EE_UNITS_DOP_POST_LOAD_TECHNOLOGY: gDataPreLoading->PostLoadTechnology(theUnit->GetPlayer()->mPlayerID, (long)inB); return 0;
    case EE_UNITS_DOP_OWN_TECH_NODE: return EEDopHandle(theUnit->GetTechTreeNode());
    case EE_UNITS_DOP_ADD_WONDER: theUnit->GetPlayer()->AddWonder(theUnit, inB != 0); return 0;
    case EE_UNITS_DOP_BEHAVIOR_GET: return EEDopHandle(EEUnitBehavior::Get((unsigned long)inB));
    case EE_UNITS_DOP_DEFAULT_BEHAVIOR: return EEDopHandle(EEUnitBehavior::sTable[5]);
    case EE_UNITS_DOP_TAGS_EXCEEDED: return theUnit->mStats->mModel->mTagPoints[theUnit->mAnimation] != NULL && theUnit->mStats->mModel->mTagPoints[theUnit->mAnimation]->GetNumTagPoints() <= theUnit->mWeaponTagPoint;
    case EE_UNITS_DOP_AREA_EFFECTS_CLEAR: theUnit->mAreaEffects.Clear(); return 0;
    case EE_UNITS_DOP_AREA_EFFECTS_ITEMS_CLEAR: theUnit->mAreaEffects.mItems.clear(); return 0;
    case EE_UNITS_DOP_IS_AUTO_WAYPOINT_GOAL: return EELocationGoalCast(theGoal) != NULL && EELocationGoalCast(theGoal)->GetIsAutoWaypoint();
    // dop_file.rs's
    // (the fields' reads, writes and copies: Rust over the record, dop_file.rs)
    case EE_UNITS_DOP_WRITE_MODEL_ID: return theFile->Write((long)theDop->mModel->mMediaIndex);
    case EE_UNITS_DOP_SEEN_IS_FOUNDATION: return theOther->IsFoundation() == true;
    case EE_UNITS_DOP_MODEL_FOUNDATION: theDop->mModel = EEGetPlayerClassGraphic(theOther->GetPlayer(), EEDopObject<EEUnit>((uint64_t)inB)->mUnitClass); return 0;
    case EE_UNITS_DOP_MODEL_OF: theDop->mModel = theSeen->GetModel(); return 0;
    case EE_UNITS_DOP_FOUNDATION_OF: theDop->mIsFoundation = theOther->IsFoundation(); return 0;
    case EE_UNITS_DOP_MESH_Z: return UFloatBits(::gWorld.mMap->mTerrainMesh.GetMeshZ(UBitsFloat((uint32_t)(inB)), UBitsFloat((uint32_t)(inC))));
    case EE_UNITS_DOP_LOAD_MEDIA: theDop->mModel->LoadMedia(); return 0;
    // dop_load.rs's live state at the first tick
    case EE_UNITS_DOP_MODEL_PARTS_OR_ZERO: return theUnit->GetModel() != NULL ? (int64_t)theUnit->GetModel()->GetNumParts() : 0;
    // dop_more.rs's (the doppelganger's Reset, Clear, RepairPointers; the unit's FinishLoad)
    case EE_UNITS_DOPX_UNLOAD_MODEL: theDop->mModel->UnloadMedia(); return 0;
    case EE_UNITS_DOPX_MEDIA: return (int64_t)(uintptr_t)EEMedia::Get((unsigned long)inB);
    case EE_UNITS_DOPX_LOAD_MEDIA: return EEDopObject<EEModel>(inA)->LoadMedia();
    case EE_UNITS_DOPX_CLAMP_FRAME: theDop->mFrame = min(theDop->mFrame, EEDopObject<EEModel>(inA)->mModel->GetFrameCount() - 1); return 0;
    case EE_UNITS_DOPX_ADD_TO_TILES: ee_units_dm_body(EE_UNITS_DM_DO_ADD_TO_TILES, static_cast<EEDoppelganger*>(theDop), theDop->mTileX, theDop->mTileY, theDop->mUnit->mUnitClass->GetUnitType() == kUnitTypeAirport); return 0;
    case EE_UNITS_DOPX_OLD_FOUNDATION: return theUnit->mIsFoundation = theUnit->GetUnitClass()->IsLandBuilding() && theUnit->GetUnitClass()->GetUnitType() != kUnitTypeFarm && !theUnit->mIsBuilt && theUnit->GetHitPoints() == 1;
    case EE_UNITS_DOPX_UNLOAD_CLASS_MEDIA: theUnit->GetPlayer()->UnloadUnitClassMedia(theUnit->GetUnitClass()->GetUnitType()); return 0;
    case EE_UNITS_DOPX_POST_LOAD_CLASS: gDataPreLoading->PostLoadUnitClass(theUnit->GetPlayer()->mPlayerID, theUnit->GetUnitClass()->GetUnitType()); return 0;
    case EE_UNITS_DOPX_BASE_FINISH_LOAD: return theUnit->EEUnit::FinishLoad((long)inB, (long)inC);
    default: return 0;
    }
}

// ---- EEDoppelgangerManager.cpp (folded in, units round 16): the doppelganger pools and their tiles, 0x201fd9..0x20360e
// (after EEDoppelganger.cpp; EEGhostUnit.cpp follows). vtable 0x446ed8; the pools' template members,
// EEDoppelganger's/EEComplexDoppelganger's ??_E and the chunk ctors close that unit in first-reference order.
// obj_fields.rs reads a doppelganger's record one pointer past it (after the vtable pointer); the complex one's
// EEDoppelganger is its first base and its own record follows it
static const bool sDopFieldsChecked = (reinterpret_cast<uintptr_t>(static_cast<EeUnitsDopFields*>(reinterpret_cast<EEDoppelganger*>(0x1000))) == 0x1000 + sizeof(void*)
    && reinterpret_cast<uintptr_t>(static_cast<EEDoppelganger*>(reinterpret_cast<EEComplexDoppelganger*>(0x1000))) == 0x1000
    && reinterpret_cast<uintptr_t>(static_cast<EeUnitsComplexDopFields*>(reinterpret_cast<EEComplexDoppelganger*>(0x1000))) == 0x1000 + ((sizeof(void*) + sizeof(EeUnitsDopFields) + alignof(EeUnitsComplexDopFields) - 1) / alignof(EeUnitsComplexDopFields)) * alignof(EeUnitsComplexDopFields))
    || (ESVerify(__FILE__, __LINE__, "the doppelganger's record follows its vtable pointer"), false);

// Creates the manager with empty simple and complex doppelganger pools
EEDoppelgangerManager::EEDoppelgangerManager()
{
}

// Destroys the manager (the pools free themselves)
EEDoppelgangerManager::~EEDoppelgangerManager()
{
}

// EEDoppelganger's bodies that read its unit, the unit's class or its owner (EEDoppelganger.cpp's; the others are
// inline in ee/EEDoppelganger.h)
EEModel* EEDoppelganger::GetModel() { return this->GetPlayer()->mUnitClassUpgrades[this->mUnit->mUnitClass->mUnitType]->mModel; }  // the owner's model of the class

float EEDoppelganger::GetScale() { return this->mUnit->mUnitClass->mScale; }

bool EEDoppelganger::GetIsValid() { return this->mUnit->mIsValid; }

EEPlayer* EEDoppelganger::GetPlayer() { return this->mUnit->mPlayer; }

template <class T> static T* EEDmObject(uint64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }

// The C++ of EEDoppelgangerManager's Rust bodies (ee_units dm_body.rs; EE_UNITS_DM_*): one statement of the
// originals each, in their order; inA an object (a doppelganger, a tile, a unit, a player), inB and inC values or a
// second object. The manager is gDoppelgangerManager, the one there is.
extern "C" int64_t ee_units_dm_host(int32_t inOp, uint64_t inA, int64_t inB, int64_t inC)
{
    EEDoppelgangerManager& theManager = gDoppelgangerManager;
    EEDoppelganger* theDoppelganger = EEDmObject<EEDoppelganger>(inA);
    EEMapTile* theTile = EEDmObject<EEMapTile>(inA);
    EEUnit* theUnit = EEDmObject<EEUnit>(inA);
    EEPlayer* thePlayer = EEDmObject<EEPlayer>(inA);
    RTSTileUnitNode* theNode = EEDmObject<RTSTileUnitNode>(inA);
    switch (inOp) {
    case EE_UNITS_DM_NEW: return (uint64_t)(uintptr_t)(inB != 0 ? static_cast<EEDoppelganger*>(theManager.mComplexPool.New()) : theManager.mPool.New());
    case EE_UNITS_DM_RESTORABLE: ee_gamecpp_state_restorable_push(static_cast<FSRestorable*>(theDoppelganger)); return 0;
    case EE_UNITS_DM_IS_COMPLEX: return theDoppelganger->IsComplex();
    case EE_UNITS_DM_COMPLEX_CLEAR: dynamic_cast<EEComplexDoppelganger*>(theDoppelganger)->Clear(); return 0;
    case EE_UNITS_DM_COMPLEX_POOL_DELETE: theManager.mComplexPool.Delete(dynamic_cast<EEComplexDoppelganger*>(theDoppelganger)); return 0;
    case EE_UNITS_DM_CLEAR: theDoppelganger->Clear(); return 0;
    case EE_UNITS_DM_POOL_DELETE: theManager.mPool.Delete(theDoppelganger); return 0;
    case EE_UNITS_DM_NUM_DOPPELGANGERS: return (int64_t)theTile->GetNumDoppelgangers();
    case EE_UNITS_DM_DOPPELGANGER_AT: return (uint64_t)(uintptr_t)theTile->mDoppelgangers[(size_t)inB];
    case EE_UNITS_DM_TILE_ADD: theTile->AddDoppelganger(EEDmObject<EEDoppelganger>((uint64_t)inB)); return 0;
    case EE_UNITS_DM_TILE_REMOVE: ee_gamecpp_tile_remove_image(theTile, EEDmObject<EEDoppelganger>((uint64_t)inB)); return 0;
    case EE_UNITS_DM_IS_LAND_BUILDING: return theUnit->mUnitClass->IsLandBuilding();
    case EE_UNITS_DM_IS_FOUNDATION: return theUnit->mComplexUnit->IsFoundation();
    case EE_UNITS_DM_INITIALIZE: theDoppelganger->Initialize(EEDmObject<EEUnit>((uint64_t)inB), EEDmObject<EEPlayer>((uint64_t)inC), EEDmObject<EEUnit>((uint64_t)inB)->mTile); return 0;
    case EE_UNITS_DM_MINIMAP_ADD: ee_gamecpp_minimap_doppelganger(gMiniMap, theDoppelganger, EEDmObject<EEUnit>((uint64_t)inB)->mTileX, EEDmObject<EEUnit>((uint64_t)inB)->mTileY, inC != 0, true); return 0;
    case EE_UNITS_DM_IS_WONDER: return EEDmObject<EEComplexUnit>(inA)->GetTechTreeNode() != NULL && EEDmObject<EEComplexUnit>(inA)->GetTechTreeNode()->mData->mKind == 4;
    case EE_UNITS_DM_IS_SEEN_BY: return EECombatIsSeenBy(EEDmObject<EEComplexUnit>(inA), EEDmObject<EEPlayer>((uint64_t)inB), true);
    case EE_UNITS_DM_COMPLEX_OF: return (uint64_t)(uintptr_t)theDoppelganger->GetComplexDoppelganger();
    case EE_UNITS_DM_MINIMAP_REMOVE: ee_gamecpp_minimap_doppelganger(gMiniMap, theDoppelganger, (long)inB, (long)inC, false, false); return 0;
    case EE_UNITS_DM_MINIMAP_REMOVE_WALL: ee_gamecpp_minimap_doppelganger(gMiniMap, theDoppelganger, (long)inB, (long)inC, true, false); return 0;
    // EEDoppelganger's (dm_dop.rs)
    case EE_UNITS_DM_DG_LOAD_MEDIA: theDoppelganger->mUnit->mStats->mModel->LoadMedia(); return 0;
    case EE_UNITS_DM_DG_UNLOAD_MEDIA: theDoppelganger->mUnit->mStats->mModel->UnloadMedia(); return 0;
    case EE_UNITS_DM_DG_POOL_DUMP: theManager.mPool.DumpStats(false); return 0;
    case EE_UNITS_DM_DG_POOL_RELEASE: theManager.mPool.Release(); return 0;
    case EE_UNITS_DM_DG_COMPLEX_POOL_DUMP: theManager.mComplexPool.DumpStats(false); return 0;
    case EE_UNITS_DM_DG_COMPLEX_POOL_RELEASE: theManager.mComplexPool.Release(); return 0;
    default: return 0;
    }
}
