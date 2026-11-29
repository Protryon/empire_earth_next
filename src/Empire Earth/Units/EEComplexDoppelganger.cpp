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

// port (save version 0.256): each loaded unit's contact (collision) list as saved, by unit id, head first. The load
// makes its own contacts while it places the units, and EEPhysicsModel reads the list before it rebuilds it (a unit
// without contacts skips its collision step), so the loaded units collided differently in their first tick. Put back
// at the first tick in two passes over every unit (clear, then add): ClearContacts also removes the unit from its
// contacts' lists, so a unit-by-unit rebuild would undo its neighbours'.
static std::vector<std::pair<std::pair<EEComplexUnit*, unsigned long>, std::vector<unsigned long> > > sLoadedContacts;

static EEComplexUnit* LoadedComplexUnit(unsigned long inID) { return EEUnitCast<EEComplexUnit>(static_cast<EEUnit*>(gWorld.GetUnit(inID))); }

static void RestoreLoadedContacts() { ee_units_dop_body(EE_UNITS_DOP_DO_RESTORE_CONTACTS, NULL, NULL, 0, 0); }  // dop_file.rs

// the load's scratch values: the build queue entry's second, the slot of the next held unit or unit variable
static unsigned long sLoadSecond;
static size_t sLoadSlot;

// A unit's Load (inLoad) or Save: the Rust body (ee_units unit_load.rs, unit_save.rs) over the records of the unit's
// parts (inDepth 0: RTSUnit's alone, 1: with EEUnit's, 2: with EEComplexUnit's, whose load has a stand-in goal queue
// and whose versions name the live and running state) and EEUnitSaveOperation's parts
long EEUnitFile(bool inLoad, RTSUnit* inUnit, int inDepth, unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& ioFile)
{
    EEUnit* theUnit = inDepth >= 1 ? static_cast<EEUnit*>(inUnit) : NULL;
    EEComplexUnit* theComplex = inDepth >= 2 ? static_cast<EEComplexUnit*>(inUnit) : NULL;
    std::unique_ptr<EEUnitVectorItem> theGoals(inLoad && theComplex != NULL ? new EEUnitVectorItem(theComplex) : NULL);
    EEUnitSaveContext theContext = {inUnit, &ioFile, inMajorVersion, inMinorVersion, theGoals.get()};
    EeUnitsUnitSaveIn theIn = {(uint32_t)inMajorVersion, (uint32_t)inMinorVersion,
                               (uint8_t)(theComplex != NULL && EESaveHasLiveState(inMajorVersion, inMinorVersion)),
                               (uint8_t)(theComplex != NULL && EESaveHasRunningState(inMajorVersion, inMinorVersion))};
    return inLoad ? ee_units_unit_load(&theContext, &EEUnitSaveOperation, inUnit, theUnit, theComplex, &theIn)
                  : ee_units_unit_save(&theContext, &EEUnitSaveOperation, inUnit, theUnit, theComplex, &theIn);
}

// RepairPointers's locals (the cargo and research kept, the new turret angles)
static std::vector<EEComplexUnit*> sRepairCargo;
static std::vector<EEProductionEntry> sRepairResearch;
static float* sRepairTurrets;

template <class T> static T* EEDopObject(uint64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }

// an ignored target of dop_load.rs's six values (tile x, y, from x, y, unit id, time)
static EEComplexUnitAttacker EEDopAttacker(const int64_t* inValues)
{
    return EEComplexUnitAttacker{(long)inValues[0], (long)inValues[1], (long)inValues[2], (long)inValues[3], (unsigned long)inValues[4], (unsigned long)inValues[5]};
}

template <class T> static uint64_t EEDopHandle(T* inObject) { return (uint64_t)(uintptr_t)inObject; }

// dop_file.rs's scratch values: the contacts being restored (the originals' locals; the loaded model id is a Rust cell)
static EeUnitsFinishLoadIn sDopMaxima;   // FinishLoad's maxima (dop_more.rs)
static std::vector<std::pair<std::pair<EEComplexUnit*, unsigned long>, std::vector<unsigned long> > > sDopContacts;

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
    case EE_UNITS_DOP_BUILD_QUEUE_CLEAR: theUnit->mBuildQueue.clear(); return 0;
    case EE_UNITS_DOP_CITIZEN_QUEUE_CLEAR: theUnit->mCitizenBuildQueue.clear(); return 0;
    case EE_UNITS_DOP_CARGO_CLEAR: theUnit->mCargo.clear(); return 0;
    case EE_UNITS_DOP_GOAL_REPAIR: return theGoal->RepairPointers((unsigned long)inB, (unsigned long)inC);
    case EE_UNITS_DOP_ATTACKER_IS_OTHER: return (EEComplexUnit*)(uintptr_t)static_cast<EEUGRust*>(theGoal)->Attack().attacker != theUnit;
    case EE_UNITS_DOP_GOAL_QUEUE_CLEAR: theUnit->mGoalQueues[(size_t)inB].Clear(); return 0;
    case EE_UNITS_DOP_CITIZEN_COUNT: return (int64_t)theUnit->mCitizenBuildQueue.size();
    case EE_UNITS_DOP_CITIZEN_RESOLVE: theUnit->mCitizenBuildQueue[(size_t)inB] = static_cast<EEUnit*>(gWorld.GetUnit(USavedID(theUnit->mCitizenBuildQueue[(size_t)inB]))); return 0;
    case EE_UNITS_DOP_CITIZEN_REFERENCE: theUnit->mCitizenBuildQueue[(size_t)inB]->Reference(); return 0;
    case EE_UNITS_DOP_HAS_LOADED_ID: return ee_units_lists_has(theUnit->GetPlayer()->mLists, EE_UNITS_LISTS_LOADED_IDS, (unsigned long)inB);
    case EE_UNITS_DOP_WORLD_COMPLEX: return EEDopHandle(EEUnitCast<EEComplexUnit>(gWorld.GetUnit((unsigned long)inB)));
    case EE_UNITS_DOP_REFERENCE: EEDopObject<RTSUnit>(inA)->Reference(); return 0;
    case EE_UNITS_DOP_SCRATCH_CARGO_CLEAR: sRepairCargo.clear(); return 0;
    case EE_UNITS_DOP_SCRATCH_CARGO_PUSH: sRepairCargo.push_back(theOther); return 0;
    case EE_UNITS_DOP_CARGO_ASSIGN: theUnit->mCargo = sRepairCargo; return 0;
    case EE_UNITS_DOP_ADD_REPATROL: ee_units_player_rest(theUnit->GetPlayer(), EE_UNITS_PLAYER_REST_ADD_TO_REPATROL, (uint64_t)(int64_t)(uintptr_t)(void*)theUnit, 0, 0); return 0;
    case EE_UNITS_DOP_LOCATION_AUTO: return EELocationGoalCast(theGoal)->GetIsAutoWaypoint() == true;
    case EE_UNITS_DOP_BUILD_TECH: return (long)static_cast<EEUGRust*>(theGoal)->Field(EE_UNITS_GOAL_BUILD_FIELDS, 1);
    case EE_UNITS_DOP_PLAYER_PATROL_GROUP: return EEDopHandle(reinterpret_cast<EEPPatrolGroup*>(static_cast<uintptr_t>(ee_units_player_body(theUnit->GetPlayer(), EE_UNITS_PLAYER_DO_PATROL_GROUP, (unsigned long)USavedID(theUnit->mPatrolGroup), 0, 0, 0.0f))));
    case EE_UNITS_DOP_HAS_CARGO_SELF: return theOther->HasCargo(theUnit);
    case EE_UNITS_DOP_HAS_CARGO_ID: return theOther->HasCargo(reinterpret_cast<EEComplexUnit*>(theUnit->mUnitID));
    case EE_UNITS_DOP_IS_LAND_BUILDING: return theUnit->GetUnitClass()->IsLandBuilding();
    case EE_UNITS_DOP_SCRATCH_RESEARCH_CLEAR: sRepairResearch.clear(); return 0;
    case EE_UNITS_DOP_SCRATCH_RESEARCH_PUSH: sRepairResearch.push_back(theUnit->mBuildQueue[(size_t)inB]); return 0;
    case EE_UNITS_DOP_BUILD_QUEUE_ASSIGN: theUnit->mBuildQueue = sRepairResearch; return 0;
    case EE_UNITS_DOP_GATHERED_LINK: return EEDopHandle(dynamic_cast<EEUnit*>(gWorld.GetUnit(USavedID(theUnit->mGatheredResource))));
    case EE_UNITS_DOP_HAS_GHOSTS: return EESaveHasGhosts((unsigned long)inB, (unsigned long)inC);
    case EE_UNITS_DOP_FIND_LOADED_GHOST: return EEDopHandle(EEFindLoadedGhost((unsigned long)inB));
    case EE_UNITS_DOP_MINE_LINK: return EEDopHandle(dynamic_cast<EEUnit*>(gWorld.GetUnit(USavedID(theUnit->mMine))));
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
    case EE_UNITS_DOP_HELD_RESOLVE: theUnit->mHeldUnits[(size_t)inB] = EEUnitCast<EEComplexUnit>(gWorld.GetUnit(USavedID(theUnit->mHeldUnits[(size_t)inB]))); return 0;
    case EE_UNITS_DOP_HELD_ERASE: theUnit->mHeldUnits.erase(theUnit->mHeldUnits.begin() + (size_t)inB); return 0;
    case EE_UNITS_DOP_ADD_STRANDED: ee_units_lists_add(theUnit->GetPlayer()->mLists, EE_UNITS_LISTS_STRANDED, (int64_t)(uintptr_t)(void*)static_cast<EEUnit*>(theUnit)); return 0;
    case EE_UNITS_DOP_HAS_LIVE_STATE: return EESaveHasLiveState((unsigned long)inB, (unsigned long)inC);
    case EE_UNITS_DOP_BEHAVIOR_GET: return EEDopHandle(EEUnitBehavior::Get((unsigned long)inB));
    case EE_UNITS_DOP_DEFAULT_BEHAVIOR: return EEDopHandle(EEUnitBehavior::sTable[5]);
    case EE_UNITS_DOP_TAGS_EXCEEDED: return theUnit->mStats->mModel->mTagPoints[theUnit->mAnimation] != NULL && theUnit->mStats->mModel->mTagPoints[theUnit->mAnimation]->GetNumTagPoints() <= theUnit->mWeaponTagPoint;
    case EE_UNITS_DOP_LAST_RESOURCE_LINK: return EEDopHandle(dynamic_cast<EEUnit*>(gWorld.GetUnit(USavedID(theUnit->mLastResource))));
    case EE_UNITS_DOP_AREA_EFFECTS_CLEAR: theUnit->mAreaEffects.Clear(); return 0;
    case EE_UNITS_DOP_AREA_EFFECTS_ITEMS_CLEAR: theUnit->mAreaEffects.mItems.clear(); return 0;
    case EE_UNITS_DOP_MAKE_AREA_EFFECTS: ee_units_cu_body(EE_UNITS_CU_DO_MAKE_AREA_EFFECTS, theUnit, 0, 0, 0); return 0;
    case EE_UNITS_DOP_HAS_RUNNING_STATE: return EESaveHasRunningState((unsigned long)inB, (unsigned long)inC);
    case EE_UNITS_DOP_IS_AUTO_WAYPOINT_GOAL: return EELocationGoalCast(theGoal) != NULL && EELocationGoalCast(theGoal)->GetIsAutoWaypoint();
    case EE_UNITS_DOP_FIRST_QUEUE_POP_BACK: (theUnit->mGoalQueues[0]).GoalOp(3, 0, NULL); return 0;
    // dop_file.rs's
    case EE_UNITS_DOP_BASE_LOAD: return theDop->EEDoppelganger::Load((unsigned long)inB, (unsigned long)inC, *theFile);
    case EE_UNITS_DOP_LOAD_TRANSFORMATION: theDop->mTransformation.Load(*theFile); return 0;
    case EE_UNITS_DOP_READ_MODEL_ID: return theFile->Read(*EEDopObject<long>((uint64_t)inB));
    // (the fields' reads, writes and copies: Rust over the record, dop_file.rs)
    case EE_UNITS_DOP_BASE_SAVE: return theDop->EEDoppelganger::Save((unsigned long)inB, (unsigned long)inC, *theFile);
    case EE_UNITS_DOP_SAVE_TRANSFORMATION: theDop->mTransformation.Save(*theFile); return 0;
    case EE_UNITS_DOP_WRITE_MODEL_ID: return theFile->Write((long)theDop->mModel->mMediaIndex);
    case EE_UNITS_DOP_BASE_INITIALIZE: theDop->EEDoppelganger::Initialize(theSeen, EEDopObject<EEPlayer>((uint64_t)inB), EEDopObject<RTSTile>((uint64_t)inC)); return 0;
    case EE_UNITS_DOP_SEEN_IS_FOUNDATION: return theOther->IsFoundation() == true;
    case EE_UNITS_DOP_MODEL_FOUNDATION: theDop->mModel = EEGetPlayerClassGraphic(theOther->GetPlayer(), EEDopObject<EEUnit>((uint64_t)inB)->mUnitClass); return 0;
    case EE_UNITS_DOP_MODEL_OF: theDop->mModel = theSeen->GetModel(); return 0;
    case EE_UNITS_DOP_TRANSFORMATION_OF: theDop->mTransformation = theOther->mPhysicalModel.GetLocation(); return 0;
    case EE_UNITS_DOP_FOUNDATION_OF: theDop->mIsFoundation = theOther->IsFoundation(); return 0;
    case EE_UNITS_DOP_IDENTITY: theDop->mTransformation.MakeIdentity(); return 0;
    case EE_UNITS_DOP_MESH_Z: return UFloatBits(::gWorld.mMap->mTerrainMesh.GetMeshZ(UBitsFloat((uint32_t)(inB)), UBitsFloat((uint32_t)(inC))));
    case EE_UNITS_DOP_SET_POSITION: theDop->mTransformation.SetPosition(GE3DPoint(UBitsFloat((uint32_t)(inB)), UBitsFloat((uint32_t)(inC)), UBitsFloat((uint32_t)((int64_t)inA)))); return 0;
    case EE_UNITS_DOP_LOAD_MEDIA: theDop->mModel->LoadMedia(); return 0;
    case EE_UNITS_DOP_BASE_INITIALIZE_COPY: theDop->EEDoppelganger::Initialize(EEDopObject<EEDoppelganger>(inA), EEDopObject<EEPlayer>((uint64_t)inB), EEDopObject<RTSTile>((uint64_t)inC)); return 0;
    case EE_UNITS_DOP_COPY_TRANSFORMATION: theDop->mTransformation = dynamic_cast<EEComplexDoppelganger*>(EEDopObject<EEDoppelganger>(inA))->mTransformation; return 0;
    case EE_UNITS_DOP_CONTACTS_TAKE: sDopContacts.clear(); sDopContacts.swap(sLoadedContacts); return 0;
    case EE_UNITS_DOP_CONTACTS_COUNT: return (int64_t)sDopContacts.size();
    case EE_UNITS_DOP_CONTACTS_VALID: return static_cast<RTSUnit*>(sDopContacts[(size_t)inB].first.first) == gWorld.GetUnit(sDopContacts[(size_t)inB].first.second);
    case EE_UNITS_DOP_CONTACTS_CLEAR: ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_CONTACTS, sDopContacts[(size_t)inB].first.first, 0, 0, 0); return 0;
    case EE_UNITS_DOP_CONTACTS_ID_COUNT: return (int64_t)sDopContacts[(size_t)inB].second.size();
    case EE_UNITS_DOP_CONTACTS_UNIT: return EEDopHandle(LoadedComplexUnit(sDopContacts[(size_t)inB].second[(size_t)inC]));
    case EE_UNITS_DOP_CONTACTS_ADD: ee_units_cu_body(EE_UNITS_CU_DO_ADD_CONTACT, (sDopContacts[(size_t)inB].first.first), (int64_t)(uintptr_t)theOther, 0, 0); return 0;
    // dop_load.rs's live state at the first tick
    case EE_UNITS_DOP_IS_WORLD_UNIT: return static_cast<RTSUnit*>(theUnit) == gWorld.GetUnit((unsigned long)inB);
    case EE_UNITS_DOP_IGNORED_TARGETS_CLEAR: theUnit->mIgnoredTargets.clear(); return 0;
    case EE_UNITS_DOP_IGNORED_TARGETS_PUSH: theUnit->mIgnoredTargets.push_back(EEDopAttacker(EEDopObject<const int64_t>(inA))); return 0;
    case EE_UNITS_DOP_BOUNDED_PATH_TILES_CLEAR: theUnit->mBoundedPathTiles.clear(); return 0;
    case EE_UNITS_DOP_BOUNDED_PATH_TILES_PUSH: theUnit->mBoundedPathTiles.push_back(U2DPoint<long>((long)inB, (long)inC)); return 0;
    case EE_UNITS_DOP_SET_FRAME: theUnit->mPhysicalModel.SetFrame((unsigned long)inB); return 0;
    case EE_UNITS_DOP_MODEL_PARTS_OR_ZERO: return theUnit->GetModel() != NULL ? (int64_t)theUnit->GetModel()->GetNumParts() : 0;
    // dop_more.rs's (the doppelganger's Reset, Clear, RepairPointers; the unit's FinishLoad)
    case EE_UNITS_DOPX_BASE_CLEAR: theDop->EEDoppelganger::Clear(); return 0;
    case EE_UNITS_DOPX_UNLOAD_MODEL: theDop->mModel->UnloadMedia(); return 0;
    case EE_UNITS_DOPX_BASE_REPAIR: return theDop->EEDoppelganger::RepairPointers((unsigned long)inB, (unsigned long)inC);
    case EE_UNITS_DOPX_MEDIA: return (int64_t)(uintptr_t)EEMedia::Get((unsigned long)inB);
    case EE_UNITS_DOPX_LOAD_MEDIA: return EEDopObject<EEModel>(inA)->LoadMedia();
    case EE_UNITS_DOPX_CLAMP_FRAME: theDop->mFrame = min(theDop->mFrame, EEDopObject<EEModel>(inA)->mModel->GetFrameCount() - 1); return 0;
    case EE_UNITS_DOPX_ADD_TO_TILES: ee_units_dm_body(EE_UNITS_DM_DO_ADD_TO_TILES, static_cast<EEDoppelganger*>(theDop), theDop->mTileX, theDop->mTileY, theDop->mUnit->mUnitClass->GetUnitType() == kUnitTypeAirport); return 0;
    case EE_UNITS_DOPX_FREE: gDoppelgangerManager.Free(theDop); return 0;
    case EE_UNITS_DOPX_FINISH_FRACTIONS: ee_units_unit_finish_fractions(theUnit, &(sDopMaxima = EeUnitsFinishLoadIn{theUnit->mStats->mMaxHitPoints, theUnit->mStats->mFlightTime, theUnit->GetUnitClass()->mGarrisonCapacity, theUnit->mStats->mPower})); return 0;
    case EE_UNITS_DOPX_OLD_FOUNDATION: return theUnit->mIsFoundation = theUnit->GetUnitClass()->IsLandBuilding() && theUnit->GetUnitClass()->GetUnitType() != kUnitTypeFarm && !theUnit->mIsBuilt && theUnit->GetHitPoints() == 1;
    case EE_UNITS_DOPX_UNLOAD_CLASS_MEDIA: theUnit->GetPlayer()->UnloadUnitClassMedia(theUnit->GetUnitClass()->GetUnitType()); return 0;
    case EE_UNITS_DOPX_POST_LOAD_CLASS: gDataPreLoading->PostLoadUnitClass(theUnit->GetPlayer()->mPlayerID, theUnit->GetUnitClass()->GetUnitType()); return 0;
    case EE_UNITS_DOPX_BASE_FINISH_LOAD: return theUnit->EEUnit::FinishLoad((long)inB, (long)inC);
    default: return 0;
    }
}

// The C++ parts of the units' saves (ee_units unit_save.rs): the file's primitives with the overload the original
// called, the composite members' Save and Load, and the loads' sets that call a method. The ids, maxima, floats, the
// vectors' and the contacts' sections and the loads' plain stores are read and written in place (ee_units
// unit_save_views.rs); the deques' and goal queues' sections, the path goal, the herd, the location and path loads and
// the compound sets are Rust (the units' lane, round 8: ee_units dop_save.rs), each statement an EE_UNITS_DOPS_* case
// (the shared locals below stand for the original's)
static U2DPoint<long> sSaveGoalTile;
static GETransformation sLoadLocation(false);
static EEComplexUnitWaypoint sLoadWaypoint;

int32_t EEUnitSaveOperation(void* inContext, int32_t inOp, uint32_t inIndex, EeUnitsUnitSaveIo* io)
{
    EEUnitSaveContext& theContext = *static_cast<EEUnitSaveContext*>(inContext);
    FSFile& outFile = *theContext.mFile;
    FSFile& inFile = outFile;
    EEUnit* theUnit = static_cast<EEUnit*>(theContext.mUnit);   // (the unit operations only)
    EEComplexUnit* theComplex = static_cast<EEComplexUnit*>(theUnit);   // (the complex operations only)
    if (EESaveIsPrimitive(inOp))
        return ee_units_save_primitive(&outFile, inOp, io);
    switch (inOp) {
    case EE_UNITS_UNIT_SAVE_PART:
        switch (inIndex) {
        case EE_UNITS_UNIT_SAVE_PART_PROJECTILE_START: return theComplex->mProjectileStart.Save(outFile);
        case EE_UNITS_UNIT_SAVE_PART_LOCATION: return theComplex->mPhysicalModel.GetLocation().Save(outFile);
        case EE_UNITS_UNIT_SAVE_PART_ANGULAR_VELOCITY: return theComplex->mAngularVelocity.Save(outFile);
        case EE_UNITS_UNIT_SAVE_PART_ORIENTATION: return theComplex->mOrientation.Save(outFile);
        case EE_UNITS_UNIT_SAVE_PART_U0DC: return theComplex->mU0DC.Save(outFile);
        case EE_UNITS_UNIT_SAVE_PART_COLOR: return theComplex->mColor.Save(outFile);
        case EE_UNITS_UNIT_SAVE_PART_FIRE_EFFECT: return outFile.Write(theComplex->mFireEffect.mValue);
        case EE_UNITS_UNIT_SAVE_PART_LAST_MAP_POSITION: return theComplex->mLastMapPosition.Save(outFile);
        default: return 0;
        }
    // ---- dop_save.rs's statements
    case EE_UNITS_DOPS_CITIZEN_QUEUE_SIZE: io->i = (int64_t)theComplex->mCitizenBuildQueue.size(); return 0;
    case EE_UNITS_DOPS_CITIZEN_VALID: io->i = theComplex->mCitizenBuildQueue[inIndex]->mIsValid; return 0;
    case EE_UNITS_DOPS_CITIZEN_ID: io->i = (int64_t)theComplex->mCitizenBuildQueue[inIndex]->mUnitID; return 0;
    case EE_UNITS_DOPS_WAYPOINT_COUNT: io->i = (int64_t)theComplex->mWaypoints.size(); return 0;
    case EE_UNITS_DOPS_WAYPOINT_SAVE_LOCATION: return theComplex->mWaypoints[inIndex].mLocation.Save(outFile);
    case EE_UNITS_DOPS_WAYPOINT_DISTANCE: io->f = theComplex->mWaypoints[inIndex].mDistance; return 0;
    case EE_UNITS_DOPS_WAYPOINT_START_DISTANCE: io->f = theComplex->mWaypoints[inIndex].mStartDistance; return 0;
    case EE_UNITS_DOPS_MODEL_PARTS: io->i = (int64_t)theComplex->GetModel()->GetNumParts(); return 0;
    case EE_UNITS_DOPS_GOAL_QUEUE_SAVE: return theComplex->mGoalQueues[inIndex].Save(theContext.mMajorVersion, theContext.mMinorVersion, outFile);
    case EE_UNITS_DOPS_IGNORED_COUNT: io->i = (int64_t)theComplex->mIgnoredTargets.size(); return 0;
    case EE_UNITS_DOPS_IGNORED_TILE_X: io->i = theComplex->mIgnoredTargets[inIndex].mTileX; return 0;
    case EE_UNITS_DOPS_IGNORED_TILE_Y: io->i = theComplex->mIgnoredTargets[inIndex].mTileY; return 0;
    case EE_UNITS_DOPS_IGNORED_FROM_X: io->i = theComplex->mIgnoredTargets[inIndex].mFromX; return 0;
    case EE_UNITS_DOPS_IGNORED_FROM_Y: io->i = theComplex->mIgnoredTargets[inIndex].mFromY; return 0;
    case EE_UNITS_DOPS_IGNORED_UNIT_ID: io->i = (int64_t)theComplex->mIgnoredTargets[inIndex].mUnitID; return 0;
    case EE_UNITS_DOPS_IGNORED_TIME: io->i = (int64_t)theComplex->mIgnoredTargets[inIndex].mTime; return 0;
    case EE_UNITS_DOPS_PATH_GOAL: io->b = gPathManager.GetPathGoal(theComplex, sSaveGoalTile) ? 1 : 0; return 0;
    case EE_UNITS_DOPS_TILE_SAVE: return sSaveGoalTile.Save(outFile);
    case EE_UNITS_DOPS_TILE_RESET: sSaveGoalTile = U2DPoint<long>(); return 0;
    case EE_UNITS_DOPS_HERD_HAS_UNIT: theComplex->mHerd->HasUnit(theComplex); return 0;
    case EE_UNITS_DOPS_LOCATION_LOAD: return sLoadLocation.Load(inFile);
    case EE_UNITS_DOPS_SET_LOCATION: theComplex->mPhysicalModel.SetLocation(sLoadLocation); return 0;
    case EE_UNITS_DOPS_TILE_LOAD: return sSaveGoalTile.Load(inFile);
    case EE_UNITS_DOPS_ADD_PENDING: gPathManager.AddPending(theComplex->mUnitID, sSaveGoalTile); return 0;
    case EE_UNITS_DOPS_LOADING_SCENARIO: io->i = GetIsLoadingScenario() ? 1 : 0; return 0;
    case EE_UNITS_DOPS_SET_SCALE: theComplex->mPhysicalModel.SetScale(io->f); return 0;
    case EE_UNITS_DOPS_FINDS_ACTION: return theComplex->GetUnitClass()->FindAction((unsigned long)io->i) != NULL;
    case EE_UNITS_DOPS_DEREFERENCE_LAST_ATTACKER: theComplex->mLastAttacker->Dereference(); return 0;
    case EE_UNITS_DOPS_DEREFERENCE_OWNER: theComplex->mOwner->Dereference(); return 0;
    case EE_UNITS_DOPS_WAYPOINTS_CLEAR: theComplex->mWaypoints.clear(); return 0;
    case EE_UNITS_DOPS_WAYPOINT_LOAD_LOCATION: return sLoadWaypoint.mLocation.Load(inFile);
    case EE_UNITS_DOPS_SET_WAYPOINT_DISTANCE: sLoadWaypoint.mDistance = io->f; return 0;
    case EE_UNITS_DOPS_SET_WAYPOINT_START_DISTANCE: sLoadWaypoint.mStartDistance = io->f; return 0;
    case EE_UNITS_DOPS_WAYPOINT_PUSH: theComplex->mWaypoints.push_back(sLoadWaypoint); return 0;
    case EE_UNITS_DOPS_GOAL_QUEUE_LOAD: return theComplex->mGoalQueues[inIndex].Load(theContext.mMajorVersion, theContext.mMinorVersion, inFile);
    case EE_UNITS_DOPS_SPARE_QUEUE_LOAD: return theContext.mGoals->Load(theContext.mMajorVersion, theContext.mMinorVersion, inFile);
    case EE_UNITS_DOPS_READ_CONVERSION_EFFECT: return inFile.Read(theComplex->mConversionEffect.mValue);
    case EE_UNITS_DOPS_READ_HEAL_EFFECT: return inFile.Read(theComplex->mHealEffect.mValue);
    // ---- the loads (ee_units unit_load.rs)
    case EE_UNITS_UNIT_LOAD_TURRET_ANGLE: return inFile.Read(theComplex->mTurretAngles[inIndex]);
    case EE_UNITS_UNIT_LOAD_PART:
        switch (inIndex) {
        case EE_UNITS_UNIT_LOAD_PART_PROJECTILE_START: return theComplex->mProjectileStart.Load(inFile);
        case EE_UNITS_UNIT_LOAD_PART_ANGULAR_VELOCITY: return theComplex->mAngularVelocity.Load(inFile);
        case EE_UNITS_UNIT_LOAD_PART_ORIENTATION: return theComplex->mOrientation.Load(inFile);
        case EE_UNITS_UNIT_LOAD_PART_U0DC: return theComplex->mU0DC.Load(inFile);
        case EE_UNITS_UNIT_LOAD_PART_COLOR: return theComplex->mColor.Load(inFile);
        case EE_UNITS_UNIT_LOAD_PART_FIRE_EFFECT: return inFile.Read(theComplex->mFireEffect.mValue);
        case EE_UNITS_UNIT_LOAD_PART_LAST_MAP_POSITION: return theComplex->mLastMapPosition.Load(inFile);
        case EE_UNITS_UNIT_LOAD_PART_CONTACT_X: return inFile.Read(theComplex->mInitialContactLocation.mX);
        case EE_UNITS_UNIT_LOAD_PART_CONTACT_Y: return inFile.Read(theComplex->mInitialContactLocation.mY);
        case EE_UNITS_UNIT_LOAD_PART_CONTACT_Z: return inFile.Read(theComplex->mInitialContactLocation.mZ);
        default: return 0;
        }
    case EE_UNITS_UNIT_LOAD_SET:
        switch (inIndex) {
        case EE_UNITS_UNIT_LOAD_SET_TURRETS: ee_units_cu_more(EE_UNITS_CUM_DO_RESIZE_TURRETS, theComplex, (int64_t)(unsigned long)((long)io->i), 0, 0, 0.0f, 0.0f, 0.0f, NULL, NULL); return 0;
        // dop_load.rs's sections
        case EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_CLEAR: theComplex->mBuildQueue.clear(); return 0;
        case EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_SECOND: sLoadSecond = (unsigned long)io->i; return 0;
        case EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_PUSH: theComplex->mBuildQueue.push_back(EEProductionEntry{(long)io->i, sLoadSecond}); return 0;
        case EE_UNITS_UNIT_LOAD_SET_CITIZEN_QUEUE_CLEAR: theComplex->mCitizenBuildQueue.clear(); return 0;
        case EE_UNITS_UNIT_LOAD_SET_CITIZEN_QUEUE_PUSH: theComplex->mCitizenBuildQueue.push_back(reinterpret_cast<EEUnit*>((unsigned long)io->i)); return 0;
        case EE_UNITS_UNIT_LOAD_SET_CARGO_CLEAR: theComplex->mCargo.clear(); return 0;
        case EE_UNITS_UNIT_LOAD_SET_CARGO_PUSH: theComplex->mCargo.push_back(reinterpret_cast<EEComplexUnit*>((unsigned long)io->i)); return 0;
        case EE_UNITS_UNIT_LOAD_SET_HELD_RESIZE: theComplex->mHeldUnits.resize((long)io->i, NULL); return 0;
        case EE_UNITS_UNIT_LOAD_SET_SLOT: sLoadSlot = (size_t)io->i; return 0;
        case EE_UNITS_UNIT_LOAD_SET_HELD_UNIT: theComplex->mHeldUnits[sLoadSlot] = reinterpret_cast<EEComplexUnit*>((unsigned long)io->i); return 0;
        case EE_UNITS_UNIT_LOAD_SET_UNIT_VARIABLE: theComplex->mUnitVariables[sLoadSlot] = (long)io->i; return 0;
        case EE_UNITS_UNIT_LOAD_SET_LIVE_REGISTER:
            EEAfterLoad([theSelf = theComplex, theID = (uint32_t)theComplex->mUnitID,
                         theLive = std::shared_ptr<void>((void*)(uintptr_t)io->i, &ee_units_unit_live_free)]() { ee_units_unit_live_apply(theSelf, theID, theLive.get()); });
            return 0;
        case EE_UNITS_UNIT_LOAD_SET_CONTACTS_REGISTER: EEAfterLoad(RestoreLoadedContacts); return 0;
        case EE_UNITS_UNIT_LOAD_SET_CONTACTS_BEGIN: sLoadedContacts.push_back(std::make_pair(std::make_pair(theComplex, (unsigned long)theComplex->mUnitID), std::vector<unsigned long>())); return 0;
        case EE_UNITS_UNIT_LOAD_SET_CONTACT_ID: sLoadedContacts.back().second.push_back((unsigned long)io->i); return 0;
        default: return 0;
        }
    case EE_UNITS_UNIT_LOAD_GET:
        switch (inIndex) {
        case EE_UNITS_UNIT_LOAD_GET_CONTACTS_EMPTY: io->i = sLoadedContacts.empty(); return 0;
        default: return 0;
        }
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

// Returns whether a terrain kind is land (not deep or shallow water, cliff or space)
// Kinds 1, 9, 10, 12 are not land. An ordinary function at the end of this unit, called from EEGhostUnit.cpp
// and EECloakingUtilities.cpp 0x23d2f9 (provisional name)
bool EEIsLandTerrain(long inTerrainType) { return inTerrainType != kTerrainDeepWater && inTerrainType != kTerrainShallowWater && inTerrainType != kTerrainCliff && inTerrainType != kTerrainSpace; }

// dm_body.rs's scratch value: the saved game's file (Load's local; the values read are dm_body.rs's cells, read into
// by address: inA)
static FSFile* sDmFile;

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
    case EE_UNITS_DM_SET_FILE: sDmFile = EEDmObject<FSFile>(inA); return 0;
    case EE_UNITS_DM_READ_ULONG: return sDmFile->Read(*EEDmObject<unsigned long>(inA));
    case EE_UNITS_DM_READ_LONG: return sDmFile->Read(*EEDmObject<long>(inA));
    case EE_UNITS_DM_READ_BOOL: return sDmFile->Read(*EEDmObject<bool>(inA));
    case EE_UNITS_DM_NEW: return (uint64_t)(uintptr_t)(inB != 0 ? static_cast<EEDoppelganger*>(theManager.mComplexPool.New()) : theManager.mPool.New());
    case EE_UNITS_DM_LOAD: theDoppelganger->Load((unsigned long)inB, (unsigned long)inC, *sDmFile); return 0;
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
    case EE_UNITS_DM_DG_REFERENCE: theUnit->Reference(); return 0;
    case EE_UNITS_DM_DG_DEREFERENCE: theUnit->Dereference(); return 0;
    case EE_UNITS_DM_DG_SAVED_PLAYER: return (int32_t)USavedID(theDoppelganger->mPlayer);
    case EE_UNITS_DM_DG_SAVED_UNIT: return (uint64_t)(uintptr_t)static_cast<EEUnit*>(::gWorld.GetUnit(USavedID(theDoppelganger->mUnit)));
    case EE_UNITS_DM_DG_WRITE_BOOL: return sDmFile->Write((bool)(inB != 0));
    case EE_UNITS_DM_DG_WRITE_ULONG: return sDmFile->Write((unsigned long)inB);
    case EE_UNITS_DM_DG_POOL_DUMP: theManager.mPool.DumpStats(false); return 0;
    case EE_UNITS_DM_DG_POOL_RELEASE: theManager.mPool.Release(); return 0;
    case EE_UNITS_DM_DG_COMPLEX_POOL_DUMP: theManager.mComplexPool.DumpStats(false); return 0;
    case EE_UNITS_DM_DG_COMPLEX_POOL_RELEASE: theManager.mComplexPool.Release(); return 0;
    default: return 0;
    }
}
