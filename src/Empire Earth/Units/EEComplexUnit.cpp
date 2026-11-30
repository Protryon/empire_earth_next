// C:\EEX\Empire Earth\Units\EEComplexUnit.cpp (file name inferred: no __FILE__; the keys "EEComplexUnit-*").
// The complex (mobile, goal-driven) unit: 0x1f57d3..0x2010fd. Unit flags: the exe's module set. Data: a GEColor
// 0x963228, the keys 0x963218..0x9631d0 and the pool 0x963198 (one guard byte 0x963210). Contains the helper
// classes EEUnitAreaEffectList, EEOrbital, EEMReplantFarms; the unit's template COMDATs close it.

#include <windows.h>

#include "lle/LowLevelEngine.h"
#include "lle/GETerrainMesh.h"
#include "lle/SESoundManager.h"
#include "lle/GEModel.h"
#include "lle/NEMessage.h"
#include "lle/NESynchronousCommunications.h"

#include "ee/EEPlayer.h"
#include "ee/EECombatFormulas.h"
#include "ee/EECombatGoals.h"
#include "ee/EEWorld.h"
#include "ee/EEMap.h"
#include "ee/EEMiniMap.h"
#include "ee/EEDoppelgangerManager.h"
#include "ee/EEDataPreLoading.h"
#include "ee/EEUserInterface.h"
#include "ee/EEUnitUtilities.h"
#include "ee/EEUnitClassKinds.h"
#include "ee/EEUGRust.h"
#include "ee/EEAEManager.h"
#include "ee/EEAIContinentManager.h"
#include "lle/U2DSparseArray.h"
#include "ee/EEAIContinent.h"
#include "ee/EETown.h"
#include "ee/EEMapDimensions.h"
#include "ee/EECivPowersManager.h"
#include "ee/EEUnitSetManager.h"
#include "ee/EmpireEarth.h"
#include "ee/EEPhysics.h"
#include "ee/EEAIRandom.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EERules.h"
#include "ee/EEWheel.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EEPathManager.h"
#include "ee/EEGameSound.h"
#include "ee/EEMessage.h"
#include "ee/EECommunications.h"
#include "ee/EEUnitBehavior.h"

// chain at 0x5f5954 (wrapper)
//   object 0x963198  ctor ??0?$UMemoryPool@VEEComplexUnit@@@@QAE@XZ  dtor ?Release@?$UMemoryPool@VEEComplexUnit@@@@QAE_NXZ
//   guarded dtor (byte ptr [0x963210], 0x20): a class static data member (statics of one class share the guard byte, one bit each) unless the ctor is guarded too (template static)
//   object bound as ?sMemoryPool@EEComplexUnit@@2V?$UMemoryPool@VEEComplexUnit@@@@A
UMemoryPool<EEComplexUnit> EEComplexUnit::sMemoryPool;

// EEUnitStoreModel's location was written (ee/EEUnitStore.h; was EEUnitStore.cpp): the unit from the member's offset
// (the unit classes derive singly), its record's x, y, z
#if defined(__clang__)
#pragma clang diagnostic ignored "-Winvalid-offsetof"
#endif
void EEUnitStoreMoved(const void* inModel)
{
    EEComplexUnit* theUnit = reinterpret_cast<EEComplexUnit*>(const_cast<char*>(static_cast<const char*>(inModel)) - offsetof(EEComplexUnit, mPhysicalModel));
    if (theUnit->mInUnitStore) {
        const GETransformation& theLocation = theUnit->mPhysicalModel.GetLocation();
        ee_units_store_set_location(static_cast<uint32_t>(theUnit->mUnitID), reinterpret_cast<uintptr_t>(theUnit),
                                    UFloatBits(theLocation.GetX()), UFloatBits(theLocation.GetY()), UFloatBits(theLocation.GetZ()));
    }
}

#include "ee/EEStringIDs.h"
#include "ee/EESoundObject.h"
#include "lle/UResourceFile.h"
#include "rust/game/gamecpp.h"
#include "rust/game/physics.h"
#include "rust/game/screens.h"
#include "rust/sim/combat.h"
#include "rust/sim/tech.h"
#include "rust/sim/units.h"
#include "rust/sim/world.h"   // ee_units_cu_arrays_free (world unit_arrays.rs)
#include "rust/game/tech_tree.h"
#include "ee/EEMedia.h"
#include "ee/EEInfluenceTable.h"
#include "ee/EEComputerPlayer.h"
#include "ee/EEAIForest.h"
#include "ee/EEGhostUnit.h"
#include "lle/GEViewport.h"
#include "ee/EEUnitPicker.h"
#include "rust/sim/app.h"
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include "ee/EEUnitGoal.h"
#include "ee/EEAreaUtilities.h"
#include "ee/EERulesWorld.h"
#include "rust/sim/cp.h"
#include "rust/game/rts.h"
#include "rust/base/util.h"
#include "ee/EESaveGameFiles.h"
#include "ee/EEComplexDoppelganger.h"
#include "ee/EEAIArea.h"
#include "ee/EEHerd.h"
// Original cdecl sight-map family, retained as link calls (no helper implementations).
extern bool gSightUpdatesEnabled;           // 0x4c76ec (storage: ee_game gamecpp globals.rs)

extern char gEmptyString[];

// Clears every used pool unit's reference count. The original also built a "!Leaking Unit" line per unit and walked
// the reference-counter buckets, but its report was compiled away: neither had an effect (provisional name, from
// Empire Earth.cpp)
void EEReportLeakingUnits() { ee_units_cu_tiny(EE_UNITS_CU_T_DO_REPORT_LEAKING, NULL, NULL, 0, 0, 0.0f, 0.0f, 0.0f); }  // u12a_small.rs

// Writes every used pool unit to the dump file with its class, tile, id, action and growth
// Part of EEWorld's dump; the second copy of the arguments fed a trace the shipping build compiled away
// (provisional name)
void EEDumpLeakedUnits(FSFileSpec& inFile) { ee_units_cu_small(EE_UNITS_CU_S_DO_DUMP_LEAKED, NULL, &inFile, 0); }  // cu_small.rs

// the Rust dump's text into the out-of-sync file
static void EEDumpWrite(void* inFile, const char* inText, size_t inLength) { fwrite(inText, 1, inLength, static_cast<FILE*>(inFile)); }

// SightOn's and SightOff's host (ee_units sight.rs, sight_host.rs; EE_UNITS_SIGHT_*): the unit's and players' reads and
// the sight's world calls, each as the original made it (inOn: SightOn's Add, else SightOff's Remove)
extern "C" int64_t ee_units_sight_host(int32_t inOp, uint8_t inOn, uint64_t inA, uint64_t inB, int64_t inC, int64_t inD,
                                       float (*ioF)[3], EeUnitsSightUnit* outUnit)
{
    EEComplexUnit* theUnit = (EEComplexUnit*)(uintptr_t)inA;
    EEPlayer* thePlayer = (EEPlayer*)(uintptr_t)inA;
    float* f = *ioF;
    // (the world's and the players' plain reads are Rust's: ee_units sight_host.rs)
    switch (inOp) {
    case EE_UNITS_SIGHT_U_LAND_BUILDING: return theUnit->GetUnitClass()->IsLandBuilding();
    case EE_UNITS_SIGHT_U_NODE_KIND: return theUnit->GetTechTreeNode() != NULL ? (int32_t)theUnit->GetTechTreeNode()->mData->mKind : -1;
    case EE_UNITS_SIGHT_ENABLED: return gSightUpdatesEnabled;
    case EE_UNITS_SIGHT_FOUNDATION: return theUnit->IsFoundation();
    case EE_UNITS_SIGHT_CENTER: theUnit->AddCenterOffset(f[0], f[1]); return 0;
    case EE_UNITS_SIGHT_ALLIED: return thePlayer->IsAlliedWith((EEPlayer*)(uintptr_t)inB);
    case EE_UNITS_SIGHT_SHOW: ee_gamecpp_minimap_count_cell(gMiniMap, (long)inC, (long)inD, true); return 0;
    case EE_UNITS_SIGHT_SHOW_TILE: ::gWorld.mMap->mTerrainMesh.ReferenceTile((long)inC, (long)inD); return 0;
    case EE_UNITS_SIGHT_SHOW_OFF: ee_gamecpp_minimap_count_cell(gMiniMap, (long)inC, (long)inD, false); return 0;
    case EE_UNITS_SIGHT_SHOW_TILE_OFF: ::gWorld.mMap->mTerrainMesh.DereferenceTile((long)inC, (long)inD); return 0;
    // the tile sight's (ee_units tile_sight_host.rs; units round 14: was ee_units_tile_sight_host, EESightRings.cpp)
    case EE_UNITS_TILE_SIGHT_SHOWN: ee_units_dm_body(EE_UNITS_DM_DO_TILE_SHOWN, reinterpret_cast<EETile*>((uintptr_t)inA), (long)inC, (long)inD, (int64_t)(uintptr_t)((EEPlayer*)(uintptr_t)inB)); return 0;
    case EE_UNITS_TILE_SIGHT_HIDDEN: ee_units_dm_body(EE_UNITS_DM_DO_TILE_HIDDEN, static_cast<RTSTile*>(reinterpret_cast<EETile*>((uintptr_t)inA)), (int64_t)(uintptr_t)((EEPlayer*)(uintptr_t)inB), 0, 0); return 0;
    case EE_UNITS_TILE_SIGHT_FIRST: thePlayer->mSavedGroups.Reset(0x18, 1); return 0;
    case EE_UNITS_SIGHT_WONDER: ::gWorld.mMap->AddSight(thePlayer, f[0], f[1], gWorldTable.GetFloatValue(kWorldWonderSightRadius), false); return 0;
    case EE_UNITS_SIGHT_WONDER_OFF: ::gWorld.mMap->RemoveSight(thePlayer, f[0], f[1], gWorldTable.GetFloatValue(kWorldWonderSightRadius), false); return 0;
    // the cloaking utilities' world calls (ee_units uu_cloak.rs; units round 14: EECloakingUtilities.cpp is gone)
    case EE_UNITS_CK_CAN_PLACE_DOCK: return EECanPlace(thePlayer, kUnitTypeSpaceDock, reinterpret_cast<GE3DPoint*>(f), (long)inC, (long)inD, 0, 0);
    case EE_UNITS_CK_FREE_CAMERA: return gFreeCamera;
    case EE_UNITS_CK_CREATE_CLOAK: return ::gWorld.GetEffectManager()->CreateUnitEffect(theUnit, EEGraphicEffect::Get(kGraphicEffectMarketTicketTape), reinterpret_cast<EEEffectHandle*>(f), false, 0, 0);
    case EE_UNITS_CK_DESTROY_EFFECT: ::gWorld.GetEffectManager()->DestroyEffect(*reinterpret_cast<const EEEffectHandle*>(&inC)); return 0;   // (its low 32 bits)
    case EE_UNITS_CK_SPACE_MAP: return ::gWorld.mMap->mTerrainMesh.GetIsSpaceMap();
    case EE_UNITS_CK_CONTINENT: return gContinentManager.GetContinent(EETileCoordinate((long)inC, (long)inD), kAIPathNonSpace);
    }
    return 0;
}

// FleeAfterCalamity's point ahead is the body's first two floats
static_assert(sizeof(GE2DPoint) == 2 * sizeof(float), "a GE2DPoint is two floats");

// the insurance chat line's locals (cu_small.rs: theText, thePart; the amount's digits are the body's)
static UWideString sCuInsuranceText;
static UWideString sCuInsurancePart;
// EEDumpLeakedUnits' list (its theUnits)
static std::vector<EEComplexUnit*> sCuLeaked;

// cu_dump.rs's Describe text (the original's local; the dump's record and goal location, cu_world.rs's and
// cu_life.rs's points, tiles, placement and new arrays are the Rust bodies')
static UWideString sCuText;

template <class T> static T* EECuObject(uint64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }

// The C++ of EEComplexUnit's Rust bodies (ee_units cu_body.rs; EE_UNITS_CU_*): one statement of the original bodies
// each, in their order; inA an object, inB and inC values, ioF floats in and out
// cu_more.rs's shared locals (the transformation, point and vector its bodies kept), set where they were declared
static GETransformation sCuMoreTransformation;
static GE3DPoint sCuMorePoint;
static GEVector sCuMoreVector;

extern "C" int64_t ee_units_cu_host(int32_t inOp, void* inUnit, uint64_t inA, int64_t inB, int64_t inC, float (*ioF)[4])
{
    EEComplexUnit* theUnit = static_cast<EEComplexUnit*>(inUnit);
    EEComplexUnit* theOther = EECuObject<EEComplexUnit>(inA);
    EEUnitClass* theClass = inA != 0 ? EECuObject<EEUnitClass>(inA) : theUnit->GetUnitClass();
    EEModel* theModel = EECuObject<EEModel>(inA);
    EETechTreeNode* theNode = EECuObject<EETechTreeNode>(inA);
    EEPlayer* thePlayer = EECuObject<EEPlayer>(inA);
    FILE* theFile = EECuObject<FILE>(inA);
    float* f = *ioF;
    switch (inOp) {
    // u12a_small.rs's statements (units round 12)
    case EE_UNITS_CU_T_PM_SET_XY: theUnit->mPhysicalModel.SetLocationXY(f[0], f[1]); return 0;
    case EE_UNITS_CU_T_PM_SET_XYZ: theUnit->mPhysicalModel.SetLocationXYZ(GE3DPoint(f[0], f[1], f[2])); return 0;
    case EE_UNITS_CU_T_PM_SET_LOCATION: theUnit->mPhysicalModel.SetLocation(*EECuObject<GETransformation>(inA)); return 0;
    case EE_UNITS_CU_T_PM_SET_MODEL: theUnit->mPhysicalModel.SetModel(EECuObject<GEModel>(inA)); return 0;
    case EE_UNITS_CU_T_PM_SET_TILE_SCALE: theUnit->mPhysicalModel.SetScale(theUnit->GetUnitClass()->GetTileSize()); return 0;
    case EE_UNITS_CU_T_POOL_NEW: return (int64_t)(uintptr_t)(inB != 0 ? new EEComplexUnit : EEComplexUnit::sMemoryPool.New());
    case EE_UNITS_CU_T_INIT: theUnit->Init(EECuObject<EEUnitClass>(EECuObject<uint64_t>(inA)[0]), *EECuObject<GETransformation>(EECuObject<uint64_t>(inA)[1]), EECuObject<EEPlayer>(EECuObject<uint64_t>(inA)[2]), (unsigned long)EECuObject<uint64_t>(inA)[3]); return 0;
    case EE_UNITS_CU_T_NODE_POOL_SET_SIZE: UList<EEComplexUnit*>::sNodePool.SetSize((unsigned long)inB, (unsigned long)inC, 3); return 0;
    case EE_UNITS_CU_T_POOL_SET_SIZE: return EEComplexUnit::sMemoryPool.SetSize((unsigned long)inB, (unsigned long)inC, 1);
    case EE_UNITS_CU_T_POOL_DUMP_STATS: EEComplexUnit::sMemoryPool.DumpStats(false); return 0;
    case EE_UNITS_CU_T_POOL_RELEASE: EEComplexUnit::sMemoryPool.Release(); return 0;
    case EE_UNITS_CU_T_LEAKED_ZERO_REFERENCES: sCuLeaked[(size_t)inB]->mReferenceCount = 0; return 0;
    // cu_small.rs's
    case EE_UNITS_CU_S_ANIMATION_MODEL: theUnit->mPhysicalModel.SetModel(theUnit->GetModel()->mModels[theUnit->mAnimation]); return 0;
    case EE_UNITS_CU_S_SET_MODEL_FRAME: theUnit->mPhysicalModel.SetFrame((unsigned long)inB); return 0;
    case EE_UNITS_CU_S_LEAKED_CLEAR: sCuLeaked.clear(); return 0;
    case EE_UNITS_CU_S_LEAKED_GET: EEComplexUnit::sMemoryPool.GetUsed(sCuLeaked); return 0;
    case EE_UNITS_CU_S_LEAKED_COUNT: return (int64_t)sCuLeaked.size();
    case EE_UNITS_CU_S_LEAKED_HEADER: fprintf(*EECuObject<FSFileSpec>(inA), "\n\n**********LEAKED UNITS*********\n\n"); return 0;
    case EE_UNITS_CU_S_LEAKED_LINE: fprintf(*EECuObject<FSFileSpec>(inA), "Leaking Unit: %s at (%ld,%ld). UnitID: %ld with action:%s, with %6.6f growth rate\n", (const char*)sCuLeaked[inB]->GetUnitClass()->GetName(), sCuLeaked[inB]->GetTileX(), sCuLeaked[inB]->GetTileY(), sCuLeaked[inB]->GetUnitID(), (const char*)ee_units_script_action_name((uint32_t)(sCuLeaked[inB]->mCommand->mType)), sCuLeaked[inB]->GetGrowth()); return 0;
    case EE_UNITS_CU_S_SOUND_DEREFERENCE: theUnit->mSound->Dereference(); return 0;
    case EE_UNITS_CU_S_SOUND_REFERENCE: theUnit->mSound->Reference(); return 0;
    case EE_UNITS_CU_S_DESTROY_HEAL_EFFECT: gWorld.mEffectManager->DestroyEffect(theUnit->mHealEffect); return 0;
    case EE_UNITS_CU_S_HELD_SORT: std::sort(theUnit->mHeldUnits.mData, theUnit->mHeldUnits.mData + theUnit->mHeldUnits.mCount, [](EEComplexUnit* inA, EEComplexUnit* inB) { return inA->GetGrowth() < inB->GetGrowth(); }); return 0;
    case EE_UNITS_CU_S_MINIMAP_SHOW: ee_gamecpp_minimap_move_unit(gMiniMap, theUnit, -10000, -10000, theUnit->GetTileX(), theUnit->GetTileY()); return 0;
    case EE_UNITS_CU_S_WORLD_IGNORE: EECombatWorld(EE_COMBAT_WORLD_IGNORE, theUnit, theOther); return 0;
    case EE_UNITS_CU_S_CAPTURE_IGNORE: EECombatCaptureIgnored(EE_COMBAT_XR_IGNORE, theUnit, theOther, 0, 0); return 0;
    case EE_UNITS_CU_S_WORLD_IS_IGNORED: return EECombatWorld(inB != 0 ? EE_COMBAT_WORLD_IS_IGNORED : EE_COMBAT_WORLD_IS_IGNORED_ANYWHERE, theUnit, theOther) != 0;
    case EE_UNITS_CU_S_CAPTURE_IS_IGNORED: EECombatCaptureIgnored(EE_COMBAT_XR_IS_IGNORED, theUnit, theOther, (int32_t)inB, inC != 0); return 0;
    case EE_UNITS_CU_S_WORLD_CAN_REACH: return EECombatWorld(EE_COMBAT_WORLD_CAN_REACH_UNIT, theUnit, EECuObject<EEUnit>(inA)) != 0;
    case EE_UNITS_CU_S_WORLD_BORDERING: return EECombatWorld(EE_COMBAT_WORLD_BORDERING, theUnit, EECuObject<EEUnit>(inA)) != 0;
    case EE_UNITS_CU_S_RESET: theUnit->Reset(); return 0;
    case EE_UNITS_CU_S_POOL_DELETE: EEComplexUnit::sMemoryPool.Delete(theUnit); return 0;
    case EE_UNITS_CU_S_INSURANCE_TEXT_NEW: sCuInsuranceText = UWideString(); return 0;
    case EE_UNITS_CU_S_INSURANCE_PART_NEW: sCuInsurancePart = UWideString(); return 0;
    case EE_UNITS_CU_S_INSURANCE_RECEIVED: gResource->GetString(IDS_YOU_HAVE_RECEIVED, sCuInsuranceText); return 0;
    case EE_UNITS_CU_S_INSURANCE_APPEND_AMOUNT: sCuInsuranceText += EECuObject<const char>(inA); return 0;
    case EE_UNITS_CU_S_INSURANCE_APPEND_SPACE: sCuInsuranceText += " "; return 0;
    case EE_UNITS_CU_S_INSURANCE_RESOURCE_NAME: gResource->GetString((unsigned long)inB + IDS_RESOURCE_NAME_BASE, sCuInsurancePart); return 0;
    case EE_UNITS_CU_S_INSURANCE_APPEND_PART: sCuInsuranceText += sCuInsurancePart; return 0;
    case EE_UNITS_CU_S_INSURANCE_IN_INSURANCE: gResource->GetString(IDS_IN_INSURANCE, sCuInsurancePart); return 0;
    case EE_UNITS_CU_S_INSURANCE_CHAT_LINE: gUserInterface->AddChatLogEntry(thePlayer->mColor, UWideString(gEmptyString), sCuInsuranceText, 5000, 2); return 0;
    // Kill's
    case EE_UNITS_CU_UNIT_TAKEN: ee_units_player_unit_taken(theUnit->mPlayer, theUnit, inB != 0); return 0;
    case EE_UNITS_CU_WORLD_CLEARING: return gWorld.mClearing;
    case EE_UNITS_CU_UNIT_SET: return (uint64_t)(uintptr_t)gUnitSetManager.GetSet((unsigned long)inB);
    case EE_UNITS_CU_SET_HAS_TYPE: return EECuObject<EEUnitSet>(inA)->Contains(theUnit->GetUnitClass()->GetUnitType());
    case EE_UNITS_CU_UPDATE_FREE_UNIT_POWER: thePlayer->UpdateFreeUnitPower(); return 0;
    case EE_UNITS_CU_DEBUG_DEAD_CITIZEN: ESDebugOut("EEComplexUnit::Kill - Increment dead citizen count - type - %ld\n", theUnit->GetUnitClass()->GetUnitType()); return 0;
    case EE_UNITS_CU_ACTIVATE: ee_gamecpp_world_activate(theUnit); return 0;
    case EE_UNITS_CU_SHUTDOWN: return ee_util_shutdown_in_progress();
    case EE_UNITS_CU_SWAP_KIND: return ee_physics_unit_swap_kind(gPhysics, theUnit);
    case EE_UNITS_CU_STATS_RESET: theUnit->mPlayer->mSavedGroups.Reset((long)inB, 1); return 0;
    case EE_UNITS_CU_STATS_LOWER: theUnit->mPlayer->mSavedGroups.Lower((long)inB, 1); return 0;
    case EE_UNITS_CU_HAS_INSURANCE: return gCivPowersManager.HasPower(theUnit->GetPlayer(), kCivPowerInsurance);
    case EE_UNITS_CU_INSURANCE_COVERS: return gUnitSetManager.Contains(theUnit->GetUnitClass()->GetUnitType(), (long)inB);
    case EE_UNITS_CU_DEREFERENCE: EECuObject<RTSUnit>(inA)->Dereference(); return 0;
    case EE_UNITS_CU_HOLDER_RELEASE: theUnit->mHolder->ReleaseHeld(theUnit); return 0;
    case EE_UNITS_CU_CANCEL_PATHS: gPathManager.CancelPaths(theUnit, true); return 0;
    case EE_UNITS_CU_FREE_CAMERA: return gFreeCamera;
    case EE_UNITS_CU_CREATE_REMAINS_UNIT: theUnit->GetUnitClass()->CreateRemainsUnit(theUnit); return 0;
    case EE_UNITS_CU_AFFECTING_KEEP_STRONGEST: ee_screens_ael_keep_strongest((uintptr_t)&theUnit->mAffectingAreaEffects); return 0;
    case EE_UNITS_CU_AFFECTING_CLEAR: ee_screens_ael_clear(&theUnit->mAffectingAreaEffects); return 0;
    case EE_UNITS_CU_AFFECTING_ITEMS_CLEAR: return 0;   // (after the Clear: empty)
    case EE_UNITS_CU_AREA_EFFECTS_CLEAR: ee_screens_ael_clear(&theUnit->mAreaEffects); return 0;
    case EE_UNITS_CU_AREA_EFFECTS_ITEMS_CLEAR: return 0;   // (after the Clear: empty)
    // Invalidate's
    case EE_UNITS_CU_SOUND_STOP: gSoundManager->Stop(theUnit->mSound, false); return 0;
    case EE_UNITS_CU_SOUND_DEREFERENCE: theUnit->mSound->Dereference(); return 0;
    case EE_UNITS_CU_IS_LAND_BUILDING: return theUnit->GetUnitClass()->IsLandBuilding();
    case EE_UNITS_CU_UNLOAD_BUTTONS: theUnit->mPlayer->UnloadUnitClassButtons(theUnit->GetUnitClass()->GetUnitType()); return 0;
    // StartProduction's
    case EE_UNITS_CU_CAN_PRODUCE: return ee_units_player_can_produce(theUnit->GetPlayer(), (long)inB, theUnit->GetUnitClass()->GetUnitType(), 1, false, 2, NULL);
    case EE_UNITS_CU_CLASS_IS_AIRCRAFT: return theClass->IsAircraft();
    case EE_UNITS_CU_RANDOM: return UFloatBits(gPhysics->mRandom.Generate());
    case EE_UNITS_CU_UI_UPDATE_JIT: gUserInterface->UpdateJITManufacturing(); return 0;
    case EE_UNITS_CU_REFUND_TECHNOLOGY: theUnit->GetPlayer()->RefundTechnology(theNode, theUnit->GetUnitClass()->GetUnitType(), UBitsFloat(inB)); return 0;
    // SetBuilt's (inA the part)
    case EE_UNITS_CU_EE_PLAYER: return (uint64_t)(uintptr_t)dynamic_cast<EEPlayer*>(theOther->mPlayer);
    case EE_UNITS_CU_PART_IS_LAND_BUILDING: return theOther->mUnitClass->IsLandBuilding();
    case EE_UNITS_CU_PART_UNIT_COMPLETED: ee_units_player_unit_completed(EECuObject<EEPlayer>((uint64_t)inB), theOther); return 0;
    case EE_UNITS_CU_PART_REPLANT:
        gCommunications->ProcessLocalUserInput(new EEMRecord(kMessageReplantFarms, {theOther->mUnitID}), kSlotNone);
        return 0;
    case EE_UNITS_CU_PART_LOAD_BUTTONS: theOther->mPlayer->LoadUnitClassButtons(theOther->mUnitClass->GetUnitType()); return 0;
    // StartAction's
    // SetAnimation's (inA the model)
    case EE_UNITS_CU_MODEL: return (uint64_t)(uintptr_t)theUnit->GetModel();
    case EE_UNITS_CU_PM_SET_MODEL: theUnit->mPhysicalModel.SetModel(theModel->mModels[inB]); return 0;
    case EE_UNITS_CU_PM_SET_FRAME: theUnit->mPhysicalModel.SetFrame((long)inB); return 0;
    case EE_UNITS_CU_SET_NEXT_FRAME: theUnit->SetNextFrame((long)inB); return 0;
    case EE_UNITS_CU_SOUND_STOP_UNLESS_LOOPING: gSoundManager->Stop(theUnit->mSound, !gSoundManager->GetIsLooping(theUnit->mSound)); return 0;
    case EE_UNITS_CU_MODEL_SOUND1: return (uint64_t)(uintptr_t)theModel->mSounds1[inB];
    case EE_UNITS_CU_MODEL_SOUND2: return (uint64_t)(uintptr_t)theModel->mSounds2[inB];
    case EE_UNITS_CU_SOUND_PARAMETERS: ee_units_uck_sound(theUnit->GetUnitClass(), theUnit, EECuObject<EESoundObject>(inA), &f[0], &f[1], &f[2]); return 0;
    case EE_UNITS_CU_PLAY_FRAME_SOUND: ee_units_cu_small(EE_UNITS_CU_S_DO_SET_SOUND, theUnit, (gSoundManager->PlayAndReturnReferencedNode( EECuObject<EESoundObject>(inA)->GetSampleID(), f[0], f[1], f[2], EECuObject<EESoundObject>(inA)->GetLooping(), const_cast<char*>((const char*)theUnit->GetUnitClass()->mName))), 0); return 0;
    // PayInsurance's (inA the player)
    case EE_UNITS_CU_PLAYER_REFUND_TECHNOLOGY: theUnit->mPlayer->RefundTechnology(theNode, theUnit->GetUnitClass()->GetUnitType(), UBitsFloat(inB)); return 0;
    case EE_UNITS_CU_DISBAND_EFFECT: gWorld.mEffectManager->CreateUnitEffect(theUnit, EEGraphicEffect::Get(kGraphicEffectDisbandUnitEmitter), NULL, true, 0, 0); return 0;
    case EE_UNITS_CU_INSURANCE_SOUND: return (uint64_t)(uintptr_t)EESoundObject::Get(kSoundInsuranceCollected);
    case EE_UNITS_CU_PLAY_AT_VOLUME: EECuObject<EESoundObject>(inA)->Play(EECuObject<EESoundObject>(inA)->GetVolume(), 0.0f, 1.0f); return 0;
    // FindContacts' (inA a class, 0: the unit's; a tile, a node or another unit)
    case EE_UNITS_CU_FLIES_OVER: return theClass->FliesOver();
    // the production queue's (cu_cargo.rs; inA a node or class)
    case EE_UNITS_CU_REFUND_ONE: theUnit->mPlayer->RefundTechnology(theNode, theUnit->GetUnitClass()->mUnitType, 1.0f); return 0;
    case EE_UNITS_CU_CAN_AFFORD: return theUnit->GetPlayer()->CanAfford(theNode, theUnit->GetUnitClass()->GetUnitType(), true);
    case EE_UNITS_CU_SCENARIO_GAME: return ::gWorld.mGameOptions.mIsScenarioGame;
    case EE_UNITS_CU_HERO_COUNT: return theUnit->mPlayer->GetHeroCount(1, 1);
    case EE_UNITS_CU_PAY: ee_units_player_pay(theUnit->mPlayer, theNode, theUnit->GetUnitClass()->GetUnitType(), 1.0f); return 0;
    // the cargo's (inA another unit)
    case EE_UNITS_CU_OFF_MAP_INFO: return (uint64_t)(uintptr_t)ee_units_off_map_info(theOther->mPlayer->mLists, (int64_t)(uintptr_t)(void*)static_cast<EEComplexUnit*>(theOther));
    case EE_UNITS_CU_SET_OFF_MAP_REASON: EECuObject<EEWUnitsOffMapInfo>(inA)->mReason = (long)inB; return 0;
    case EE_UNITS_CU_ACTIVE_GROUP_HAS: return ee_units_group_contains(theUnit->mPlayer->mActiveGroup, theOther);
    case EE_UNITS_CU_POST_424: ee_screens_ui_post_icon_bar_once(gUserInterface); return 0;
    case EE_UNITS_CU_UNIT_STATS_RESET: theOther->mPlayer->mSavedGroups.Reset((long)inB, 1); return 0;
    case EE_UNITS_CU_UNIT_STATS_LOWER: theOther->mPlayer->mSavedGroups.Lower((long)inB, 1); return 0;
    case EE_UNITS_CU_UNIT_CONTAINER_DEREFERENCE: theOther->mContainer->Dereference(); return 0;
    case EE_UNITS_CU_ACTIVATE_UNIT: ee_gamecpp_world_activate(theOther); return 0;
    case EE_UNITS_CU_DEACTIVATE_UNIT: ee_gamecpp_world_deactivate(theOther); return 0;
    case EE_UNITS_CU_UNIT_IS_HUMAN: return theOther->mPlayer->IsHuman();
    case EE_UNITS_CU_TRANSPORT_HAS_ROOM: return (bool)(ee_units_ucn_has_room((uint64_t)(uintptr_t)(EEUnitClassOfKind<EE_CLASS_KIND_TRANSPORT>(theUnit->GetUnitClass())), (uint64_t)(uintptr_t)(theUnit), (uint64_t)(uintptr_t)(theOther->GetComplexUnit())));
    case EE_UNITS_CU_TRANSPORT_UNLOAD_RANGE: return UFloatBits(EEUnitClassOfKind<EE_CLASS_KIND_TRANSPORT>(theUnit->GetUnitClass())->mUnloadRange);
    case EE_UNITS_CU_UNLOAD_CARGO_AT: return (uint64_t)(uintptr_t)theUnit->UnloadCargoAt((unsigned long)inB, *EECuObject<GETransformation>(inA));
    case EE_UNITS_CU_TELEPORT_IN_EFFECT: ::gWorld.GetEffectManager()->CreateUnitEffect(theOther, EEGraphicEffect::Get(kGraphicEffectCalamityTeleportIn), NULL, false, 0, 0); return 0;
    case EE_UNITS_CU_UNLOAD_FAILED_TEXT: return (long)ee_units_uck_dispatch(EE_UNITS_BODY_GET_UNLOAD_FAILED_TEXT_ID, EEUnitClassOfKind<EE_CLASS_KIND_TRANSPORT>(theUnit->GetUnitClass()), NULL, 0, 0, 0, NULL);
    case EE_UNITS_CU_ADD_EVENT: theUnit->mPlayer->mEvents.AddEvent(U2DPoint<long>(theUnit->GetTileX(), theUnit->GetTileY()), 2, theUnit->mPlayer, (long)inB, false); return 0;
    case EE_UNITS_CU_SET99_HAS_TYPE: return gUnitSetManager.GetSet(99)->Contains(theUnit->GetUnitClass()->GetUnitType());
    case EE_UNITS_CU_TRANSPORT_DOMAINS: return EEUnitClassOfKind<EE_CLASS_KIND_TRANSPORT>(theUnit->GetUnitClass())->mDomains;
    case EE_UNITS_CU_TRANSPORT_CLASS: return (uint64_t)(uintptr_t)EEUnitClassOfKind<EE_CLASS_KIND_TRANSPORT>(theUnit->GetUnitClass());
    // the build queue's and contacts'
    case EE_UNITS_CU_BUILD_GOAL_TARGET: return (uint64_t)(uintptr_t)EEBuildRepairGoalCast(theUnit->GetGoal())->GetBuildTarget();
    case EE_UNITS_CU_CONTACT_ADD_HEAD: theUnit->mContacts.AddHead(theOther); return 0;
    // cu_misc.rs's (inA a part or a model, inB a player index)
    case EE_UNITS_CU_KEEP_MAP_POSITION: theUnit->GetPosition(theUnit->mLastMapPosition); return 0;
    case EE_UNITS_CU_DESELECT: ee_units_selection(theUnit->mPlayer, 7, static_cast<EEUnit*>(theOther), 0, NULL, 0, false, false); return 0;
    case EE_UNITS_CU_PLAYER_VIEWS: return EECuObject<EEPlayer>((uint64_t)inB)->mViewedUnit == theOther;
    case EE_UNITS_CU_PLAYER_UPDATE_SELECTION: ee_units_selection(EECuObject<EEPlayer>((uint64_t)inB), 0, NULL, 0, NULL, 0, true, false); return 0;
    case EE_UNITS_CU_PLAYER_SELECTED_VIEWS: return EECuObject<EEPlayer>((uint64_t)inB)->mSelectedViewedUnit == theOther;
    case EE_UNITS_CU_PLAYER_CLEAR_SELECTED_VIEWED: ee_units_player_body(EECuObject<EEPlayer>((uint64_t)inB), EE_UNITS_PLAYER_DO_SET_SELECTED_VIEWED, 0, 0, 0, 0.0f); return 0;
    case EE_UNITS_CU_PART_KEEP_MAP_POSITION: theOther->GetPosition(theOther->mLastMapPosition); return 0;
    case EE_UNITS_CU_CAST_CALAMITY_TYPE: return EECastCalamityGoalCast(theUnit->GetGoal())->GetCalamityType();
    case EE_UNITS_CU_LOAD_BUTTONS: theUnit->GetPlayer()->LoadUnitClassButtons(theUnit->GetUnitClass()->GetUnitType()); return 0;
    case EE_UNITS_CU_PM_SET_FOUNDATION_MODEL: theUnit->mPhysicalModel.SetModel(EEGetPlayerClassGraphic(theUnit->GetPlayer(), theUnit->GetUnitClass())->mModel); return 0;
    case EE_UNITS_CU_PM_SET_ANIMATION_MODEL: theUnit->mPhysicalModel.SetModel(theModel->mModels[theUnit->mAnimation]); return 0;
    case EE_UNITS_CU_RESIZE_TURRET_ANGLES: ee_units_cu_more(EE_UNITS_CUM_DO_RESIZE_TURRETS, theUnit, (int64_t)(theModel->GetNumParts()), 0, 0, 0.0f, 0.0f, 0.0f, NULL, NULL); return 0;
    case EE_UNITS_CU_MODEL_ORBITAL_COUNT: return theModel->GetOrbitalCount();
    case EE_UNITS_CU_NEW_ORBITALS: theUnit->mOrbitals = new EEOrbital*[theUnit->mNumOrbitals]; return 0;
    case EE_UNITS_CU_NEW_ORBITAL: theUnit->mOrbitals[inB] = new EEOrbital(*theModel->mOrbitals[inB]); return 0;
    case EE_UNITS_CU_MODEL_WHEEL_COUNT: return theModel->GetWheelCount();
    case EE_UNITS_CU_NEW_WHEELS: theUnit->mWheels = new EEWheel*[theUnit->mNumWheels]; return 0;
    case EE_UNITS_CU_NEW_WHEEL: theUnit->mWheels[inB] = new EEWheel(*theModel->mWheels[inB]); return 0;
    case EE_UNITS_CU_WHEEL_ANGLE_ZERO: theUnit->mWheels[inB]->mAngle = 0.0f; return 0;
    case EE_UNITS_CU_HAS_CAMOUFLAGE: return gCivPowersManager.HasPower(theUnit->GetPlayer(), kCivPowerCamouflage);
    case EE_UNITS_CU_CAMOUFLAGE_SET: return (uint64_t)(uintptr_t)gUnitSetManager.GetSet((reinterpret_cast<EECivPower*>(ee_tech_civ_power_record((int32_t)kCivPowerCamouflage)))->mUnitSet);
    case EE_UNITS_CU_MINIMAP_REMOVE: ee_gamecpp_minimap_move_unit(gMiniMap, theUnit, -10000, -10000, theUnit->GetTileX(), theUnit->GetTileY()); return 0;
    case EE_UNITS_CU_CAMOUFLAGE_TIMING2: return gWorldTable.GetLongValue2(kWorldCamouflageTiming);
    case EE_UNITS_CU_CAMOUFLAGE_TIMING: return gWorldTable.GetLongValue(kWorldCamouflageTiming);
    case EE_UNITS_CU_RELEASE_RESOURCE_USER: ee_gamecpp_world_resource_users(&::gWorld, theUnit->mGatheredResource, -1); return 0;
    case EE_UNITS_CU_WAITING_GATHERER: return (uint64_t)(uintptr_t)EEGetWaitingGatherer(theUnit->mGatheredResource);
    case EE_UNITS_CU_ADD_RESOURCE_USER: ee_gamecpp_world_resource_users(&::gWorld, theUnit->mGatheredResource, 1); return 0;
    case EE_UNITS_CU_POST_UNLOAD_TECHNOLOGY: gDataPreLoading->PostUnloadTechnology(theUnit->mPlayer->mPlayerID, theUnit->mCurrentResearch); return 0;
    case EE_UNITS_CU_POST_LOAD_TECHNOLOGY: gDataPreLoading->PostLoadTechnology(theUnit->mPlayer->mPlayerID, (long)inB); return 0;
    case EE_UNITS_CU_DESTROY_FIRE_EFFECT: gWorld.mEffectManager->DestroyEffect(theUnit->mFireEffect); return 0;
    case EE_UNITS_CU_FLEE_GOAL: ee_units_unit_set_goal((uint64_t)(uintptr_t)theUnit, (uint64_t)(uintptr_t)(EEUGRust::NewLocation(GE2DPoint(f[0], f[1]), true, true, false, 0.0f, false, false)), 0, (int32_t)0); return 0;
    case EE_UNITS_CU_ABANDON_GOAL: theUnit->mGoalQueues[0].GetGoalAt((unsigned long)inB)->Abandon(theUnit); return 0;
    case EE_UNITS_CU_GOAL_QUEUE_CLEAR: theUnit->mGoalQueues[(size_t)inB].Clear(); return 0;
    // cu_dump.rs's
    case EE_UNITS_CU_DUMP_LOCATION_ELEMENT: f[0] = theUnit->mPhysicalModel.GetLocation().GetElement((unsigned long)inB, (unsigned long)inC); return 0;
    case EE_UNITS_CU_DUMP_PART: ee_units_complex_dump((uint32_t)inB, theUnit, theUnit, theUnit, theUnit->GetUnitClass(), theUnit->GetStats(), EECuObject<EeUnitsComplexDumpIn>((uint64_t)inC), &EEDumpWrite, theFile); return 0;
    case EE_UNITS_CU_DUMP_GROUP: fprintf(theFile, "OUT OF SYNCH DUMP:  This unit has an active group with an action of %ld\n", theUnit->GetComplexUnit()->mActiveGroup->mFields.mAction); return 0;
    case EE_UNITS_CU_DUMP_QUEUE: fprintf(theFile, "OUT OF SYNCH DUMP:  ************** GOAL Queue(%6ld) Number Of Goals(%6zu) *************\n", (long)inB, theUnit->GetComplexUnit()->mGoalQueues[(size_t)inB].mGoals.size()); return 0;
    case EE_UNITS_CU_DUMP_GOAL_KIND: fprintf(theFile, "OUT OF SYNCH DUMP:  Goal Number(%6ld) Has a type of:\t%6d\n", (long)inC, theUnit->mGoalQueues[(size_t)inB].mGoals[(size_t)inC]->mKind); return 0;
    case EE_UNITS_CU_DUMP_GOAL: theUnit->mGoalQueues[(size_t)inB].mGoals[(size_t)inC]->DumpOutOfSynch(theFile); return 0;
    case EE_UNITS_CU_DUMP_GOAL_LOCATION: theUnit->mGoalQueues[(size_t)inB].mGoals[(size_t)inC]->GetGoalLocation(*reinterpret_cast<GE3DPoint*>(f)); return 0;
    case EE_UNITS_CU_DUMP_STATE_LOCATION: theUnit->GetComplexUnit()->mGoalState->GetGoalLocation(*reinterpret_cast<GE3DPoint*>(f)); return 0;
    case EE_UNITS_CU_GOAL_AUTO_WAYPOINT: return static_cast<EEUGRust*>(theUnit->mGoalQueues[(size_t)inB].mGoals[(size_t)inC])->GetIsAutoWaypoint() == true;
    case EE_UNITS_CU_DUMP_WAYPOINT_SIZE: fprintf(theFile, "OUT OF SYNCH DUMP:  Waypoint Size:%zu\n", theUnit->GetComplexUnit()->mWaypoints.size()); return 0;
    case EE_UNITS_CU_DUMP_WAYPOINT: fprintf(theFile, "OUT OF SYNCH DUMP:  Waypoint[%ld]: X:%f, Y:%f, Z:%f\n", (long)inB, (double)theUnit->GetComplexUnit()->mWaypoints[(size_t)inB].mLocation.GetX(), (double)theUnit->GetComplexUnit()->mWaypoints[(size_t)inB].mLocation.GetY(), (double)theUnit->GetComplexUnit()->mWaypoints[(size_t)inB].mLocation.GetZ()); return 0;
    case EE_UNITS_CU_AFFECTING_SIZE: return (int64_t)theUnit->mAffectingAreaEffects.mCount;
    case EE_UNITS_CU_DUMP_AFFECTING: ee_screens_ae_dump(theUnit->mAffectingAreaEffects.mItems[(size_t)inB], theFile); return 0;
    case EE_UNITS_CU_DUMP_AREA_EFFECT: ee_screens_ae_dump(theUnit->mAreaEffects.mItems[(size_t)inB], theFile); return 0;
    case EE_UNITS_CU_DESCRIBE_BASE: ee_units_eu_describe(theUnit, &(sCuText = UWideString()), false); return 0;
    case EE_UNITS_CU_DESCRIBE_APPEND: *EECuObject<UWideString>(inA) += sCuText; return 0;
    case EE_UNITS_CU_DESCRIBE_ACTION: sprintf(sCuText, "act %s:", (const char*)ee_units_script_action_name((uint32_t)theUnit->mCommand->mType)); return 0;
    case EE_UNITS_CU_DESCRIBE_COLLISION: sprintf(sCuText, "coll %d", theUnit->mCollisionState); return 0;
    case EE_UNITS_CU_DESCRIBE_COLLISION_TILE: sprintf(sCuText, " / tile(%ld,%ld)", theUnit->mCollisionTile.mX, theUnit->mCollisionTile.mY); return 0;
    case EE_UNITS_CU_DESCRIBE_COLON: *EECuObject<UWideString>(inA) += ":"; return 0;
    case EE_UNITS_CU_DESCRIBE_VELOCITY: sprintf(sCuText, "vel %.4f:", theUnit->mVelocity); return 0;
    case EE_UNITS_CU_DESCRIBE_CLEAR: sCuText.Clear(); return 0;
    case EE_UNITS_CU_DESCRIBE_GOAL: theUnit->mGoalState->GetDebugLine(sCuText); return 0;
    // cu_world.rs's
    case EE_UNITS_CU_ATTACK_GOAL_OF: return (uint64_t)(uintptr_t)EEAttackUnitCast(theOther->GetGoal());
    case EE_UNITS_CU_ATTACK_TARGET_IS_THIS: return EECuObject<EEUGRust>(inA)->GetAttackTarget() == theUnit;
    case EE_UNITS_CU_GROUND_GOAL_OF: return (uint64_t)(uintptr_t)EEAttackGroundCast(theOther->GetGoal());
    case EE_UNITS_CU_GROUND_TARGET: return UFloatBits(inB == 0 ? EECuObject<EEUGRust>(inA)->GetGroundTarget().GetX() : EECuObject<EEUGRust>(inA)->GetGroundTarget().GetY());
    case EE_UNITS_CU_DEACTIVATE_THIS: ee_gamecpp_world_deactivate(theUnit); return 0;
    case EE_UNITS_CU_PAIRS_SIZE: return (int64_t)EECuObject<const std::vector<EEPUnitSwap> >(inA)->size();
    case EE_UNITS_CU_PAIR_UNIT: return (uint64_t)(uintptr_t)(inC == 0 ? (*EECuObject<const std::vector<EEPUnitSwap> >(inA))[(size_t)inB].mOld : (*EECuObject<const std::vector<EEPUnitSwap> >(inA))[(size_t)inB].mNew);
    case EE_UNITS_CU_GOAL_REPLACE: EECuObject<EEUnitGoal>(inA)->ReplaceUnit(EECuObject<EEComplexUnit>((uint64_t)inB), EECuObject<EEComplexUnit>((uint64_t)inC), theUnit); return 0;
    case EE_UNITS_CU_SIGHT_READY: return theUnit->mPlayer != NULL && theUnit->mPlayer->mSaveVisMap == true && theUnit->GetLineOfSight() > 0.0f && gSightUpdatesEnabled;
    case EE_UNITS_CU_MOVE_SIGHT_CIRCLE: ee_units_tile_sight_circle((uintptr_t)&::gWorld, kSightCircleMove, 4, f[0], f[1], f[2], f[3], theUnit->GetLineOfSight(), (uintptr_t)theUnit->mPlayer); return 0;
    case EE_UNITS_CU_GATE_IS_SIDE_PART: return EEUnitClassOfKind<EE_CLASS_KIND_GATE>(theUnit->GetUnitClass())->IsSidePart(theUnit);
    case EE_UNITS_CU_BALLISTIC_PITCH: return EEGetBallisticPitch(theUnit, theUnit->GetStats(), EECuObject<GE3DPoint>((uint64_t)inC), EECuObject<GE3DPoint>((uint64_t)inC) + 1, &f[0]);
    case EE_UNITS_CU_LINE_BLOCKED: return ee_units_uu_line_blocked_at(theUnit->GetTileX(), theUnit->GetTileY(), (long)inB, (long)inC, reinterpret_cast<uint64_t*>(EECuObject<EEUnit*>(inA)), EECuObject<long>(inA + sizeof(EEUnit*)), EECuObject<long>(inA + sizeof(EEUnit*)) + 1);
    case EE_UNITS_CU_CAN_GET_TO: return ::gContinentManager.CanGetTo(theUnit, (long)inB, (long)inC);
    case EE_UNITS_CU_IS_SPACE_MAP: return ::gWorld.mMap->mTerrainMesh.GetIsSpaceMap();
    case EE_UNITS_CU_CONTINENT_NON_SPACE: return ::gContinentManager.GetContinent(theUnit, kAIPathNonSpace);
    case EE_UNITS_CU_TILE_CONTINENT_NON_SPACE: return ::gContinentManager.GetContinent(EETileCoordinate((long)inB, (long)inC), kAIPathNonSpace);
    case EE_UNITS_CU_CONTINENT_AT: return (uint64_t)(uintptr_t)::gContinentManager.GetContinentAt(theOther);
    case EE_UNITS_CU_CONTINENT_CATEGORY: return EECuObject<EEAIContinent>(inA)->GetCategory();
    case EE_UNITS_CU_MAP_SIZE: return inB == 0 ? (int64_t)gMapWidth : (int64_t)gMapHeight;
    case EE_UNITS_CU_CONTINENT_ID: return ::gContinentManager.GetContinentID((long)inB, (long)inC);
    case EE_UNITS_CU_CONTINENT_BY_ID: return (uint64_t)(uintptr_t)::gContinentManager.GetContinentByID((unsigned short)inB);
    case EE_UNITS_CU_NUM_TOWNS: return (unsigned long)ee_units_lists_len(theUnit->mPlayer->mLists, EE_UNITS_LISTS_TOWNS);
    case EE_UNITS_CU_TOWN_AT: return (uint64_t)(uintptr_t)reinterpret_cast<EETown*>((uintptr_t)ee_units_lists_at(theUnit->mPlayer->mLists, EE_UNITS_LISTS_TOWNS, (unsigned long)inB));
    case EE_UNITS_CU_TOWN_CONTAINS: return EECuObject<EETown>(inA)->Contains(U2DPoint<long>((long)inB, (long)inC));
    case EE_UNITS_CU_TOWN_DISTANCE: return U2DPoint<long>((long)inB, (long)inC).DistanceToSquared(EECuObject<EETown>(inA)->GetHullClosestOutlinePoint(U2DPoint<long>((long)inB, (long)inC)));
    case EE_UNITS_CU_WAYPOINT_COUNT: return (int64_t)theUnit->mWaypoints.size();
    case EE_UNITS_CU_NEXT_WAYPOINT_POINT: (long)ee_units_waypoints_start(theUnit->mWaypoints.mList, &(*reinterpret_cast<GE3DPoint*>(f) = GE3DPoint(0.0f, 0.0f, 0.0f)).mX, NULL); return 0;
    case EE_UNITS_CU_SET_HEIGHT_AT_POINT: theUnit->SetHeight(theUnit->GetUnitClass()->GetHeightAt(theUnit, *reinterpret_cast<GE3DPoint*>(f))); return 0;
    case EE_UNITS_CU_HAS_SWIM_ANIMATION: return theUnit->HasSwimAnimation();
    case EE_UNITS_CU_IS_SWIMMING: return theUnit->IsSwimming();
    case EE_UNITS_CU_HAS_PARATROOPERS: return ::gCivPowersManager.HasPower(theUnit->GetPlayer(), kCivPowerParatroopers);
    case EE_UNITS_CU_QUEUE_GOAL: theUnit->QueueGoal(EECuObject<EEUnitGoal>(inA), (unsigned long)inB); return 0;
    case EE_UNITS_CU_AREA_EFFECTS_SIZE: return (int64_t)theUnit->mAreaEffects.mCount;
    case EE_UNITS_CU_AREA_EFFECT_RADIUS: return UFloatBits(ee_screens_ae_radius((uintptr_t)theUnit->mAreaEffects.mItems[(size_t)inB]));
    case EE_UNITS_CU_COLLECT_EFFECTS: ::gAEManager.CollectEffects(UBitsFloat(inB), *reinterpret_cast<GE2DPoint*>(f) = GE2DPoint(theUnit->mPhysicalModel.GetLocation().GetX(), theUnit->mPhysicalModel.GetLocation().GetY()), (unsigned long)inC, &theUnit->mAreaEffects, theUnit); return 0;
    case EE_UNITS_CU_AFFECTING_KIND: return theUnit->mAffectingAreaEffects.mItems[(size_t)inB]->mTemplate->mKind;
    case EE_UNITS_CU_SET_OUT_EFFECT: *EECuObject<EEGraphicEffect*>(inA) = theUnit->mAffectingAreaEffects.mItems[(size_t)inB]->mTemplate->mGraphicEffect; return 0;
    case EE_UNITS_CU_START_FANATICISM: theUnit->mCloaked = gPhysics->mGameTime + gWorldTable.GetLongValue(kWorldFanaticism); return 0;
    case EE_UNITS_CU_FANATICISM_COST: return UFloatBits(gWorldTable.GetFloatValue(kWorldFanaticism));
    case EE_UNITS_CU_CONTACT_DEREFERENCE: EECuObject<UListNode<EEComplexUnit*> >(inA)->mData->Dereference(); return 0;
    case EE_UNITS_CU_CONTACTS_CLEAR: theUnit->mContacts.Clear(); return 0;
    case EE_UNITS_CU_CONTACTS_REMOVE: theUnit->mContacts.Remove(EECuObject<UListNode<EEComplexUnit*> >(inA)); return 0;
    case EE_UNITS_CU_AFFECTING_REMOVED_FROM: ee_screens_ae_removed_from((uintptr_t)theUnit->mAffectingAreaEffects.mItems[(size_t)inB], (uintptr_t)theUnit); return 0;
    case EE_UNITS_CU_DESTROY_CONVERSION_EFFECT: gWorld.mEffectManager->DestroyEffect(theUnit->mConversionEffect); return 0;
    case EE_UNITS_CU_UNLOAD_CARGO_AT_INDEX: return (uint64_t)(uintptr_t)theUnit->UnloadCargoAt((unsigned long)inB, *EECuObject<const GETransformation>(inA));
    case EE_UNITS_CU_RELOAD_RANGE: return UFloatBits(inB == 0 ? gWorldTable.GetFloatValue(kWorldReloadTimeRandomRange) : gWorldTable.GetFloatValue2(kWorldReloadTimeRandomRange));
    case EE_UNITS_CU_RANDOM_BETWEEN: return UFloatBits(gPhysics->GetRandom(UBitsFloat(inB), UBitsFloat(inC)));
    // cu_life.rs: CopyFrom's
    case EE_UNITS_CU_COPY_LOCATION: theUnit->mPhysicalModel.SetLocation(theOther->mPhysicalModel.GetLocation()); return 0;
    case EE_UNITS_CU_PLAYER_IS_HUMAN: return theUnit->GetPlayer()->IsHuman();
    case EE_UNITS_CU_BEHAVIOR_IS: return theUnit->mBehavior == EEUnitBehavior::sTable[inB];
    case EE_UNITS_CU_BEHAVIOR_TABLE: return (uint64_t)(uintptr_t)EEUnitBehavior::sTable[inB];
    case EE_UNITS_CU_UNIT_MODEL_PARTS: return (int64_t)theOther->GetModel()->GetNumParts();
    case EE_UNITS_CU_COPY_ORBITAL_ANGLE: theUnit->mOrbitals[inB]->mAngle = theOther->mOrbitals[inB]->mAngle; return 0;
    case EE_UNITS_CU_COPY_WHEEL_ANGLE: theUnit->mWheels[inB]->mAngle = theOther->mWheels[inB]->mAngle; return 0;
    case EE_UNITS_CU_HAS_CAMOUFLAGE_POWER: return gCivPowersManager.HasPower(theUnit->GetPlayer(), kCivPowerCamouflage);
    case EE_UNITS_CU_CAMOUFLAGE_POWER_SET: return (uint64_t)(uintptr_t)gUnitSetManager.GetSet((reinterpret_cast<EECivPower*>(ee_tech_civ_power_record((int32_t)(long)(kCivPowerCamouflage))))->mUnitSet);
    case EE_UNITS_CU_SET_CONTAINS_UNIT: return EECuObject<EEUnitSet>(inA)->Contains(EECuObject<EEComplexUnit>((uint64_t)inB)->GetUnitClass()->GetUnitType());
    case EE_UNITS_CU_MOVE_PASSENGERS: EEMovePassengers(theUnit, theOther, theOther->GetPlayer() != theUnit->GetPlayer()); return 0;
    case EE_UNITS_CU_TAKE_OVER_LOAD: EETakeOverLoad(theUnit, theOther); return 0;
    case EE_UNITS_CU_SET_UNLOAD_TRANSPORT: EEUnloadGoalCast(EECuObject<EEUnitGoal>(inA))->Call(EE_UNITS_GOAL_UNLOAD_SET_TRANSPORT, (uint64_t)(uintptr_t)(theUnit)); return 0;
    case EE_UNITS_CU_GOAL_CLONE: return (uint64_t)(uintptr_t)EECuObject<EEUnitGoal>(inA)->Clone();
    case EE_UNITS_CU_QUEUE_PUSH_GOAL: theUnit->mGoalQueues[(size_t)inB].mGoals.push_back(EECuObject<EEUnitGoal>(inA)); return 0;
    case EE_UNITS_CU_GOAL_SET_QUEUE_OWNER: EECuObject<EEUnitGoal>(inA)->SetOwner(theUnit->mGoalQueues[(size_t)inB].GetUnit()); return 0;
    case EE_UNITS_CU_COPY_WAYPOINTS: theUnit->mWaypoints = theOther->mWaypoints; return 0;
    case EE_UNITS_CU_SELF_ASSIGN_AREA_EFFECTS: ee_screens_ael_assign(&theOther->mAreaEffects, &theOther->mAreaEffects); return 0;
    case EE_UNITS_CU_SELF_ASSIGN_AFFECTING: ee_screens_ael_assign(&theOther->mAffectingAreaEffects, &theOther->mAffectingAreaEffects); return 0;
    case EE_UNITS_CU_UNIT_COPY_FROM: ee_units_eu_more(EE_UNITS_EUM_DO_COPY_FROM, theUnit, EECuObject<RTSUnit>(inA), 0, 0); return 0;
    // ResetEEComplexUnit's
    case EE_UNITS_CU_RESET_WAYPOINTS: theUnit->mWaypoints.clear(); return 0;
    case EE_UNITS_CU_RESET_GOAL_QUEUES: theUnit->mGoalQueues.clear(); return 0;
    case EE_UNITS_CU_PM_CLEAR_MODEL: theUnit->mPhysicalModel.SetModel(NULL); return 0;
    case EE_UNITS_CU_PM_SET_SCALE: theUnit->mPhysicalModel.SetScale(UBitsFloat(inB)); return 0;
    case EE_UNITS_CU_PM_RESET_LOCATION: theUnit->mPhysicalModel.SetLocation(GETransformation()); return 0;
    case EE_UNITS_CU_PM_RESET_FRAME: theUnit->mPhysicalModel.SetFrame(0); return 0;
    case EE_UNITS_CU_RESIZE_GOAL_QUEUES: theUnit->mGoalQueues.resize((size_t)inB, EEUnitVectorItem(theUnit)); return 0;
    // FreeNode's
    case EE_UNITS_CU_DELETE_TURRET_ANGLES: delete[] theUnit->mTurretAngles; return 0;
    case EE_UNITS_CU_DELETE_ORBITAL: delete theUnit->mOrbitals[inB]; return 0;
    case EE_UNITS_CU_DELETE_ORBITALS: delete[] theUnit->mOrbitals; return 0;
    case EE_UNITS_CU_DELETE_WHEEL: delete theUnit->mWheels[inB]; return 0;
    case EE_UNITS_CU_DELETE_WHEELS: delete[] theUnit->mWheels; return 0;
    case EE_UNITS_CU_UNIT_FREE_NODE: ee_rts_unit_free_node(theUnit); return 0;
    // ClearGoals'
    case EE_UNITS_CU_QUEUE_ABANDON_FRONT: theUnit->mGoalQueues[(size_t)inB].GetFront()->Abandon(theUnit); return 0;
    case EE_UNITS_CU_QUEUE_POP_FRONT_GOAL: (theUnit->mGoalQueues[(size_t)inB]).GoalOp(4, 0, NULL); return 0;
    case EE_UNITS_CU_GOAL_SUITS: return EECuObject<EEUnitGoal>(inA)->Suits(theUnit);
    case EE_UNITS_CU_GOAL_START: EECuObject<EEUnitGoal>(inA)->Start(theUnit); return 0;
    // SwapGraphic's
    case EE_UNITS_CU_FLOAT_TO_LONG: return UMFloatToLong(UBitsFloat(inB));
    case EE_UNITS_CU_GRAPHIC_NUM_PARTS: return (int64_t)EECuObject<EEGraphicObject>(inA)->GetNumParts();
    case EE_UNITS_CU_SCRATCH_ANGLES_NEW: return (int64_t)(uintptr_t)new float[(size_t)inB];
    case EE_UNITS_CU_SCRATCH_ANGLE_COPY: EECuObject<float>(inA)[inB] = (unsigned long)inB < (unsigned long)inC ? theUnit->mTurretAngles[inB] : 0.0f; return 0;
    case EE_UNITS_CU_GRAPHIC_ORBITAL_COUNT: return (int64_t)EECuObject<EEGraphicObject>(inA)->GetOrbitalCount();
    case EE_UNITS_CU_SCRATCH_ORBITALS_NEW: return (int64_t)(uintptr_t)(inB != 0 ? new EEOrbital*[(size_t)inB] : NULL);
    case EE_UNITS_CU_SCRATCH_ORBITAL_NEW: EECuObject<EEOrbital*>((uint64_t)inC)[inB] = new EEOrbital(*EECuObject<EEGraphicObject>(inA)->mOrbitals[inB]); return 0;
    case EE_UNITS_CU_SCRATCH_ORBITAL_KEEP_ANGLE: EECuObject<EEOrbital*>(inA)[inB]->mAngle = theUnit->mOrbitals[inB]->mAngle; return 0;
    case EE_UNITS_CU_GRAPHIC_WHEEL_COUNT: return (int64_t)EECuObject<EEGraphicObject>(inA)->GetWheelCount();
    case EE_UNITS_CU_SCRATCH_WHEELS_NEW: return (int64_t)(uintptr_t)(inB != 0 ? new EEWheel*[(size_t)inB] : NULL);
    case EE_UNITS_CU_SCRATCH_WHEEL_NEW: EECuObject<EEWheel*>((uint64_t)inC)[inB] = new EEWheel(*EECuObject<EEGraphicObject>(inA)->mWheels[inB]); return 0;
    case EE_UNITS_CU_SCRATCH_WHEEL_KEEP_ANGLE: EECuObject<EEWheel*>(inA)[inB]->mAngle = theUnit->mWheels[inB]->mAngle; return 0;
    // StepAside's
    case EE_UNITS_CU_GATHER_GOAL: return (uint64_t)(uintptr_t)EEGatherGoalCast(theUnit->GetGoal());
    case EE_UNITS_CU_FIND_GATHER_SPOT: return EECuObject<EEUGRust>(inA)->Call(EE_UNITS_GOAL_GATHER_FIND_SPOT, (uint64_t)(uintptr_t)(theUnit)) != 0;
    case EE_UNITS_CU_SCRATCH_TILES_SHUFFLE: EEAIRandomShuffle(EECuObject<EETileCoordinate>(inA), EECuObject<EETileCoordinate>(inA) + inB); return 0;
    case EE_UNITS_CU_NEW_LOCATION_GOAL: return (uint64_t)(uintptr_t)EEUGRust::NewLocation(GE2DPoint(f[0], f[1]), false, true, false, 0.0f, false, 0);
    case EE_UNITS_CU_SET_GOAL: ee_units_unit_set_goal((uint64_t)(uintptr_t)theUnit, (uint64_t)(uintptr_t)(EECuObject<EEUnitGoal>(inA)), inB != 0, (int32_t)((long)inC)); return 0;
    // UpdateFanaticismColor's
    case EE_UNITS_CU_FANATICISM_FIELDS: return (int64_t)(uintptr_t)static_cast<EeDataGraphicEffectFields*>(EEGraphicEffect::Get(kGraphicEffectFanaticismEffect));
    case EE_UNITS_CU_SET_COLOR: theUnit->SetColor(GEColor(f[0], f[1], f[2])); return 0;
    // GetChecksum's
    case EE_UNITS_CU_GOAL_CHECKSUM: return theUnit->mComplexUnit->GetQueueGoals((unsigned long)inB)[(size_t)inC]->GetOutOfSynchChecksum();
    case EE_UNITS_CU_AFFECTING_COUNT: return (int64_t)theUnit->mAffectingAreaEffects.mCount;
    case EE_UNITS_CU_AFFECTING_CHECKSUM: return ee_screens_ae_checksum(theUnit->mAffectingAreaEffects.mItems[(size_t)inB]);
    case EE_UNITS_CU_AREA_EFFECT_COUNT: return (int64_t)theUnit->mAreaEffects.mCount;
    case EE_UNITS_CU_AREA_EFFECT_CHECKSUM: return ee_screens_ae_checksum(theUnit->mAreaEffects.mItems[(size_t)inB]);
    case EE_UNITS_CU_UNIT_CHECKSUM: return 0;   // EEUnit::GetChecksum
    // Init's
    case EE_UNITS_CU_UNIT_INIT: theUnit->EEUnit::Init(theClass, EECuObject<EEPlayer>((uint64_t)inB)); return 0;
    case EE_UNITS_CU_INIT_COLLIDABLE: theUnit->mIsCollidable = theClass->mIsCollidable && (!(theClass->mDomains & kMovementAir) || theClass->FliesOver()) && !theClass->mIsProjectile && theClass->mUnitType != kUnitTypeWaypoint; return 0;
    case EE_UNITS_CU_INIT_CAN_BE_HIDDEN: theUnit->mCanBeHidden = (!(theClass->mDomains & kMovementAir) && !theClass->mIsObstacle && !theClass->mIsProjectile && theClass->mMaxVelocity > 0.0f) || theClass->mFamily == kUnitFamilyAABuilding; return 0;
    case EE_UNITS_CU_UM_FLOOR: return UMFloor(UBitsFloat(inB));
    case EE_UNITS_CU_CREATE_AREA_EFFECT: return (uint64_t)(uintptr_t)(EEAreaEffect*)ee_screens_aem_create((uintptr_t)&gAEManager, (unsigned long)((long)inB), (uintptr_t)theUnit);
    case EE_UNITS_CU_AREA_EFFECTS_ADD: ee_screens_ael_add(&theUnit->mAreaEffects, EECuObject<EEAreaEffect>(inA)); return 0;
    case EE_UNITS_CU_EFFECT_DEREFERENCE: ee_screens_ae_dereference(EECuObject<EEAreaEffect>(inA)); return 0;
    // cu_more.rs's (QueueResearch, ResizeTurretAngles, AddCenterOffset, GetEffectHeight, PlaceOnGround, the facings)
    case EE_UNITS_CUM_TURRETS_DELETE: delete[] theUnit->mTurretAngles; return 0;
    case EE_UNITS_CUM_TURRETS_NEW: theUnit->mTurretAngles = new float[(unsigned long)inB]; return 0;
    case EE_UNITS_CUM_EFFECT_TOP: theUnit->mPhysicalModel.GetLocation().Apply(theUnit->GetModel()->mModels[theUnit->GetAnimation()]->GetBoundingBox(inB != 0 ? theUnit->mPhysicalModel.GetFrame() : 0).GetTopRightBack(), sCuMorePoint = GE3DPoint(0.0f, 0.0f, 0.0f)); return 0;
    case EE_UNITS_CUM_POINT_OUT: memcpy(f, &sCuMorePoint.mX, 3 * sizeof(float)); return 0;
    case EE_UNITS_CUM_LOAD_LOCATION: sCuMoreTransformation = theUnit->mPhysicalModel.GetLocation(); return 0;
    case EE_UNITS_CUM_LOCATION_OUT: sCuMoreTransformation.GetPosition(*reinterpret_cast<GE3DPoint*>(f)); return 0;
    case EE_UNITS_CUM_SET_YPR: sCuMoreTransformation.SetOrientationYPR(f[0], f[1], f[2]); return 0;
    case EE_UNITS_CUM_APPLY_TRANSFORMATION: theUnit->SetTransformation(sCuMoreTransformation, true); return 0;
    case EE_UNITS_CUM_GROUND_POINT: ::gWorld.mMap->GetGroundPoint(GE3DPoint(f[0], f[1], f[2]), sCuMorePoint = GE3DPoint(0.0f, 0.0f, 0.0f)); return 0;
    case EE_UNITS_CUM_CLASS_GROUND: ee_units_uck_dispatch(EE_UNITS_BODY_GROUND_LOCATION, theUnit->GetUnitClass(), NULL, 0, 0, 0, &sCuMorePoint.mX); return 0;
    case EE_UNITS_CUM_POSITION_AT_POINT: sCuMoreTransformation.SetPosition(sCuMorePoint.GetX(), sCuMorePoint.GetY(), sCuMorePoint.GetZ()); return 0;
    case EE_UNITS_CUM_APPLY_UP: sCuMoreTransformation.Apply(GEVector(0.0f, 1.0f, 0.0f), sCuMoreVector = GEVector(0.0f, 0.0f, 0.0f)); return 0;
    case EE_UNITS_CUM_VECTOR_OUT: f[0] = sCuMoreVector.GetX(), f[1] = sCuMoreVector.GetY(), f[2] = sCuMoreVector.GetZ(); return 0;
    case EE_UNITS_CUM_TERRAIN_PITCH: f[0] = ::gWorld.mMap->GetTerrainPitch(sCuMoreTransformation); return 0;
    case EE_UNITS_CUM_TERRAIN_ROLL: f[0] = ::gWorld.mMap->GetTerrainRoll(sCuMoreTransformation); return 0;
    case EE_UNITS_CUM_SET_LOCATION: theUnit->mPhysicalModel.SetLocation(sCuMoreTransformation); return 0;
    case EE_UNITS_CUM_HAS_MODEL: return EECuObject<EEUnit>(inA)->GetComplexUnit() != NULL && EECuObject<EEUnit>(inA)->GetModel()->mModel != NULL;
    case EE_UNITS_CUM_TOP_POINT_OF: memcpy(f, &EECuObject<EEUnit>(inA)->GetModel()->mTopPoint.mX, 3 * sizeof(float)); return 0;
    case EE_UNITS_CUM_APPLY_OF: EECuObject<EEUnit>(inA)->GetComplexUnit()->mPhysicalModel.GetLocation().Apply(GE3DPoint(f[0], f[1], f[2]), sCuMorePoint); return 0;
    case EE_UNITS_CUM_POSITION_OF: EECuObject<EEUnit>(inA)->GetPosition(sCuMorePoint); return 0;
    // the C++ calls of the Rust path bodies (ee_sim::units waypoints.rs, ee_sim::astar pm_apply.rs; inA a goal or a
    // value; units round 14: was ee_units_wp_host)
    case EE_UNITS_WP_SET_GOAL: ee_units_unit_set_goal((uint64_t)(uintptr_t)theUnit, (uint64_t)(uintptr_t)EECuObject<EEUnitGoal>(inA), 1, (int32_t)0); return 0;
    case EE_UNITS_WP_INSERT_GOAL: theUnit->mGoalQueues[0].Insert(1, EECuObject<EEUnitGoal>(inA)); return 0;
    case EE_UNITS_WP_START_ACTION: ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, theUnit, (long)((unsigned long)inA), 0, 0); return 0;
    case EE_UNITS_WP_ACTION_CHANGED: ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, theUnit->GetUnitClass(), theUnit, 0, 0, 0, 0.0f); return 0;
    case EE_UNITS_WP_IS_HUMAN: return theUnit->GetPlayer()->IsHuman();
    case EE_UNITS_WP_REGION_SIZE: return gEEAIRegionSize;
    case EE_UNITS_WP_GOAL_POINT: *reinterpret_cast<GE3DPoint*>(f) = EEUnitGoal::PointOf(ee_units_goal_location_point_any(EECuObject<EEUnitGoal>(inA)->Base())); return 0;
    // the point's copy in f[0..3], the tile's two longs after it (waypoints.rs)
    case EE_UNITS_WP_CLOSEST_TILE: ::gWorld.GetMap()->GetClosestTile(reinterpret_cast<GE3DPoint*>(f), reinterpret_cast<long*>(f + 4), reinterpret_cast<long*>(f + 4) + 1); return 0;
    }
    return 0;
}

// ---- EEWheel.cpp's bodies (0x23c83a..0x23ceca: the wheels' update and some cdecl unit helpers; units round 11:
// the file is gone)

// (the wheel's construction, destruction and EEIsWheelModel: EEGraphicObject.cpp, which makes the wheels)

// Rolls the wheel back by the unit's travel this tick (speed or turn rate, whichever is the larger share of its top)
// over its scaled radius, in physics actions 0, 4 and 5 above a tenth of the top; wraps the angle by a full turn
void EEWheel::Update(EEComplexUnit* inUnit)
{
    this->mAngle = ee_units_cu_wheel_angle(EeUnitsWheelIn{this->mAngle, inUnit->mPhysicalModel.GetScale(), this->mRadius,
        (uint32_t)inUnit->mCurrentPhysicsAction, inUnit->mVelocity, inUnit->mAngularVelocity.mYaw, inUnit->mStats->GetInverseMaxVelocity(),
        (float)(inUnit->mStats->mInverseMaxAngularVelocity), inUnit->mStats->GetMaxVelocity(), gPhysics->GetTickSeconds()});   // cu_wheel.rs
}

// Returns the unit's attack animation set: 0xb for the special attack of Roman Legionnaires and capital ships,
// 8 when it fires high over walls, else 0
long EEGetAttackFrameSet(EEComplexUnit* inUnit)
{
    return ee_units_cu_attack_frame_set(inUnit->mIsSpecialAttack, (uint32_t)inUnit->mUnitClass->mUnitType, inUnit->mStats->mCanFireOverWalls,
                                        inUnit->mIsFiringHigh);   // cu_wheel.rs
}

// Replaces a target the unit can't reach: with its position when that is reachable, else with a reachable spot up to
// 9 tiles away, halved toward the target to within half a tile (the unit's position when none is found; Rust)
void EEFindLandingPoint(EEComplexUnit* inUnit, GE3DPoint* ioTarget) { ee_units_find_landing_point((uint64_t)(uintptr_t)inUnit, (float(*)[3])&ioTarget->mX); }  // ee_sim units landing.rs

// Returns a resource's market price (1..1000) from the world table's rate and the player's trade balance in it;
// 1 lower when inBuy is set, else 1 higher
long EEGetTradePrice(EEPlayer* inPlayer, long inResource, unsigned char inBuy)
{
    float theRate = 1.0f;
    long theTrade = inPlayer->mResourceTrade[inResource - 2];
    switch (inResource) {
    case 2: theRate = gWorldTable.GetFloatValue(kWorldTradeRateFoodWood); break;
    case 3: theRate = gWorldTable.GetFloatValue2(kWorldTradeRateFoodWood); break;
    case 4: theRate = gWorldTable.GetFloatValue(kWorldTradeRateStoneIron); break;
    case 6: theRate = gWorldTable.GetFloatValue2(kWorldTradeRateStoneIron); break;
    }
    return (long)ee_netmsg_trade_price(theRate, theTrade, inBuy);   // the price curve (ee_netmsg execute.rs)
}

// Picks a point 4..12 tiles from the unit along its goal-to-unit heading (+-20 degrees) on its land continent, up to
// 13 tries; returns whether found, else writes its position ((0, 0) when it has no goal)
// cdecl with a real GE2DPoint output: EEComplexUnit::FleeAfterCalamity and 0xbaab pass one (provisional name)
bool EEGetRandomPointAhead(EEComplexUnit* inUnit, GE2DPoint* outPoint) { return ee_units_random_point_ahead((uint64_t)(uintptr_t)inUnit, (float(*)[2])&outPoint->mX); }  // ee_sim units landing.rs

// Returns the unit type of the player's farms: 0x33a once the robotic farm upgrade is researched, else 0x2a
long EEGetFarmType(EEPlayer* inPlayer) { return inPlayer->mTechnologies->Get(kTechRoboticFarmUpgrade)->mIsResearched ? 0x33a : 0x2a; }

// out of line from ee/EEUnitVectorItem.h (its Rust function headers stay out of it)
size_t EEGoalDeque::size() const { return ee_units_gq_len(this->mQueue); }
EEUnitGoal* EEGoalDeque::operator[](size_t inIndex) const { return Goal(ee_units_gq_get(this->mQueue, inIndex)); }
void EEGoalDeque::push_back(EEUnitGoal* inGoal) { ee_units_gq_edit(this->mQueue, 0, 0, 0, H(inGoal)); }
EEUnitVectorItem::EEUnitVectorItem(EEComplexUnit* inUnit) { this->mGoals.mQueue = ee_units_gq_new(EEGoalDeque::H(inUnit)); }
EEUnitVectorItem::EEUnitVectorItem(const EEUnitVectorItem& inItem) { this->mGoals.mQueue = ee_units_gq_copy(inItem.mGoals.mQueue); }
EEUnitVectorItem::~EEUnitVectorItem() { ee_units_gq_free(this->mGoals.mQueue); }

EEUnitVectorItem& EEUnitVectorItem::operator=(const EEUnitVectorItem& inItem)
{
    ee_units_gq_assign(this->mGoals.mQueue, inItem.mGoals.mQueue);
    return *this;
}

void EEUnitVectorItem::Clear() { ee_units_gq_clear(this->mGoals.mQueue); }
EEComplexUnit* EEUnitVectorItem::GetUnit() const { return reinterpret_cast<EEComplexUnit*>(static_cast<uintptr_t>(ee_units_gq_unit(this->mGoals.mQueue))); }
unsigned long EEUnitVectorItem::GetTimeLeft() { return ee_units_gq_timer(this->mGoals.mQueue, 0, 0); }
void EEUnitVectorItem::AddTime(long inTime) { ee_units_gq_timer(this->mGoals.mQueue, 1, inTime); }
long EEUnitVectorItem::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_units_gq_load_file(this->mGoals.mQueue, &inFile, inMajorVersion, inMinorVersion); }
long EEUnitVectorItem::Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_units_gq_save_file(this->mGoals.mQueue, &outFile, inMajorVersion, inMinorVersion); }
void EEUnitVectorItem::GoalOp(int32_t inOp, unsigned long inIndex, EEUnitGoal* inGoal) { ee_units_gq_goal_op(this->mGoals.mQueue, inOp, inIndex, EEGoalDeque::H(inGoal)); }


// out of line from ee/EEUnit.h (its Rust function headers stay out of it)
EEWaypointList::EEWaypointList() : mList(ee_units_waypoints_new()) {}
EEWaypointList::EEWaypointList(const EEWaypointList& inOther) : mList(ee_units_waypoints_new()) { ee_units_waypoints_assign(this->mList, inOther.mList); }
EEWaypointList::~EEWaypointList() { ee_units_waypoints_free(this->mList); }
EEWaypointList& EEWaypointList::operator=(const EEWaypointList& inOther) { ee_units_waypoints_assign(this->mList, inOther.mList); return *this; }
size_t EEWaypointList::size() const { return ee_units_waypoints_len(this->mList); }
const EEComplexUnitWaypoint& EEWaypointList::operator[](size_t inIndex) const { return *reinterpret_cast<const EEComplexUnitWaypoint*>(ee_units_waypoints_at(this->mList, inIndex)); }
void EEWaypointList::push_back(const EEComplexUnitWaypoint& inWaypoint) { ee_units_waypoints_push(this->mList, reinterpret_cast<const EeUnitsWaypoint*>(&inWaypoint)); }
void EEWaypointList::clear() { ee_units_waypoints_clear(this->mList); }
float EEComplexUnit::DistanceSquaredTo(EEComplexUnit* inUnit) { return ee_units_cu_distance_squared(&this->mPhysicalModel.GetLocation().mMatrix, &inUnit->mPhysicalModel.GetLocation().mMatrix); }
bool EEComplexUnit::StepAside(EEPlayer* inPlayer, EEUnitClass* inClass, long inX, long inY, bool inForce) { return ee_units_cu_step_aside(this, inPlayer, inClass, inX, inY, inForce) != 0; }
void EEComplexUnit::ReplaceUnit(EEComplexUnit* inOld, EEComplexUnit* inNew) { ee_units_cu_body(EE_UNITS_CU_DO_REPLACE_UNIT, this, (int64_t)(uintptr_t)inOld, (int64_t)(uintptr_t)inNew, 0); }


void EEComplexUnit::SetTransformation(const GETransformation& inTransformation, bool inUpdateTiles) { ee_units_cu_tiny(EE_UNITS_CU_T_DO_SET_TRANSFORMATION, this, &inTransformation, inUpdateTiles, 0, inTransformation.GetX(), inTransformation.GetY(), 0.0f); }
bool EEComplexUnit::GetEffect(long inKind, EEGraphicEffect*& outEffect) { return ee_units_cu_body(EE_UNITS_CU_DO_GET_EFFECT, this, inKind, (int64_t)(uintptr_t)&outEffect, 0) != 0; }
long EEComplexUnit::NextWaypoint() { return ee_units_waypoints_next((uint64_t)(uintptr_t)this); }
bool EEComplexUnit::IsOnOtherContinentThan(EEComplexUnit* inUnit) { return ee_units_cu_body(EE_UNITS_CU_DO_IS_ON_OTHER_CONTINENT_THAN, this, (int64_t)(uintptr_t)inUnit, 0, 0) != 0; }

EEUnitGoal* EEComplexUnit::GetQueuedGoal(unsigned long inIndex)
{
    return (EEUnitGoal*)(uintptr_t)ee_units_unit_queued_goal((uint64_t)(uintptr_t)this, (uint32_t)inIndex);
}

bool EEComplexUnit::IsTargetIgnored(EEComplexUnit* inTarget, bool inCheckLocation) { return ee_units_cu_small(EE_UNITS_CU_S_DO_IS_TARGET_IGNORED, this, inTarget, inCheckLocation) != 0; }
bool EEComplexUnit::IsInReach(EEUnit* inTarget) { return ee_units_cu_tiny(EE_UNITS_CU_T_DO_IS_IN_REACH, this, inTarget, 0, 0, 0.0f, 0.0f, 0.0f) != 0; }
void EEComplexUnit::AddCenterOffset(float& ioX, float& ioY) { ee_units_cu_more(EE_UNITS_CUM_DO_CENTER_OFFSET, this, 0, 0, 0, ioX, ioY, 0.0f, &ioX, &ioY); }
bool EEComplexUnit::CanDelete() { return ee_units_cu_body(EE_UNITS_CU_DO_CAN_DELETE, this, 0, 0, 0) != 0; }
bool EEComplexUnit::CanReachTile(long inX, long inY) { return ee_units_cu_body(EE_UNITS_CU_DO_CAN_REACH_TILE, this, inX, inY, 0) != 0; }
void EEComplexUnit::ContinueProduction() { if (this->mProductionTime == 0 && this->GetBuildQueueSize() != 0) ee_units_cu_body(EE_UNITS_CU_DO_START_PRODUCTION, this, 0, 0, 0); }
void EEComplexUnit::SetGrowth(float inScale) { ee_units_cu_body(EE_UNITS_CU_DO_SET_GROWTH, this, UFloatBits(inScale), 0, 0); }
void EEComplexUnit::SetVelocity(float inValue) { ee_units_cu_set_velocity(this, this, inValue); }
float EEComplexUnit::GetMaxAngularVelocity() { return ee_units_pm_unit_rate(this, EE_UNITS_PM_RATE_MAX_ANGULAR_VELOCITY); }
void EEComplexUnit::SetLocation(const GE3DPoint& inLocation, bool inUpdateTiles) { ee_units_cu_tiny(EE_UNITS_CU_T_DO_SET_LOCATION, this, NULL, inUpdateTiles, 0, inLocation.GetX(), inLocation.GetY(), inLocation.GetZ()); }
void EEComplexUnit::SetBuilt(long inIsBuilt, long inUpdateSight, long inLoadButtons) { ee_units_cu_body(EE_UNITS_CU_DO_SET_BUILT, this, inIsBuilt, inUpdateSight, inLoadButtons); }
EETown* EEComplexUnit::FindNearestTown() { return reinterpret_cast<EETown*>(static_cast<uintptr_t>(ee_units_cu_body(EE_UNITS_CU_DO_FIND_NEAREST_TOWN, this, 0, 0, 0))); }
float EEComplexUnit::DistanceSquaredToTileXY(long inTileX, long inTileY) { return ee_units_cu_distance_squared_to_tile(&this->mPhysicalModel.GetLocation().mMatrix, inTileX, inTileY); }
void EEComplexUnit::SetDisabled(bool inAway, long inReason) { ee_units_cu_body(EE_UNITS_CU_DO_SET_DISABLED, this, inAway, inReason, 0); }
EEComplexUnit::EEComplexUnit() { this->mAreaEffects = EeAreaEffectList(); this->mAffectingAreaEffects = EeAreaEffectList(); ee_units_eu_more(EE_UNITS_EUM_DO_CONSTRUCT_COMPLEX, static_cast<EEUnit*>(this), NULL, 0, 0); }
EEComplexUnit::~EEComplexUnit() { this->FreeNode(); ee_screens_ael_clear(&this->mAffectingAreaEffects); ee_screens_ael_clear(&this->mAreaEffects); ee_units_cu_arrays_free(this); }   // the area-effect lists, the containers' storage (Rust arrays)

void EEComplexUnit::Init(EEUnitClass* inClass, const GETransformation& inPlacement,
                         EEPlayer* inPlayer, unsigned long inGoalQueueCount)
{ ee_units_cu_init(this, inClass, &inPlacement, inPlayer, (uint32_t)inGoalQueueCount); }
EEComplexUnit* EEComplexUnit::Create() { return reinterpret_cast<EEComplexUnit*>(static_cast<uintptr_t>(ee_units_cu_tiny(EE_UNITS_CU_T_DO_CREATE, NULL, NULL, 0, 0, 0.0f, 0.0f, 0.0f))); }
EEComplexUnit* EEComplexUnit::Create(EEUnitClass* inClass, const GETransformation& inTransformation, EEPlayer* inPlayer, unsigned long inGoalQueueCount) { return static_cast<EEComplexUnit*>(ee_units_cu_create_init(inClass, &inTransformation, inPlayer, inGoalQueueCount)); }
bool EEComplexUnit::SetPoolSize(unsigned long inChunkSize, unsigned long inMaxChunks) { return ee_units_cu_tiny(EE_UNITS_CU_T_DO_SET_POOL_SIZE, NULL, NULL, inChunkSize, inMaxChunks, 0.0f, 0.0f, 0.0f) != 0; }
bool EEComplexUnit::HasEffect(long inKind) { return ee_units_cu_tiny(EE_UNITS_CU_T_DO_HAS_EFFECT, this, NULL, inKind, 0, 0.0f, 0.0f, 0.0f) != 0; }
float EEComplexUnit::DistanceSquared3D(const GE3DPoint& inPoint) { return ee_units_uc_rest_f(EE_UNITS_UC_DO_R_DISTANCE_3D, NULL, this, 0, inPoint.mX, inPoint.mY, inPoint.mZ); }
EEUnitGoal* EEComplexUnit::RefreshGoals() { return (EEUnitGoal*)(uintptr_t)ee_units_unit_refresh_goals((uint64_t)(uintptr_t)this); }
void EEComplexUnit::SetCloakableChain(bool inValue) { ee_units_cloak_chain((uint64_t)(uintptr_t)static_cast<RTSUnit*>(this), 0, inValue); }
void EEComplexUnit::SetCloakedChain(bool inValue) { ee_units_cloak_chain((uint64_t)(uintptr_t)static_cast<RTSUnit*>(this), 1, inValue); }
bool EEComplexUnit::AddGarrison(long inAmount, long inGarrisonPopulation) { return ee_units_cu_body(EE_UNITS_CU_DO_ADD_GARRISON, this, inAmount, inGarrisonPopulation, 0) != 0; }
EEComplexUnit* EEComplexUnit::FindPassenger(unsigned long inUnitID) { return reinterpret_cast<EEComplexUnit*>(static_cast<uintptr_t>(ee_units_cu_body(EE_UNITS_CU_DO_FIND_PASSENGER, this, inUnitID, 0, 0))); }
EEComplexUnit* EEComplexUnit::UnloadCargoAt(unsigned long inIndex, const GETransformation& inLocation) { return reinterpret_cast<EEComplexUnit*>(static_cast<uintptr_t>( ee_units_cu_body(EE_UNITS_CU_DO_UNLOAD_CARGO_AT, this, inIndex, (int64_t)(uintptr_t)&inLocation, 0))); }
EEComplexUnit* EEComplexUnit::UnloadCargoByID(unsigned long inUnitID, const GETransformation& inLocation) { return reinterpret_cast<EEComplexUnit*>(static_cast<uintptr_t>(ee_units_cu_body(EE_UNITS_CU_DO_UNLOAD_CARGO_BY_ID, this, inUnitID, (int64_t)(uintptr_t)&inLocation, 0))); }
void EEComplexUnit::SetLocationXY(float inX, float inY, bool inUpdateTiles) { ee_units_cu_tiny(EE_UNITS_CU_T_DO_SET_LOCATION_XY, this, NULL, inUpdateTiles, 0, inX, inY, 0.0f); }
bool EEComplexUnit::ReleaseHeld(EEComplexUnit* inUnit) { return ee_units_cu_body(EE_UNITS_CU_DO_RELEASE_HELD, this, (int64_t)(uintptr_t)inUnit, 0, 0) != 0; }
float EEComplexUnit::GetInverseMaxVelocity() { return ee_units_uc_rest_f(EE_UNITS_UC_DO_R_INVERSE_MAX_VELOCITY, NULL, this, 0, 0.0f, 0.0f, 0.0f); }
void EEComplexUnit::ReleasePool() { ee_units_cu_tiny(EE_UNITS_CU_T_DO_RELEASE_POOL, NULL, NULL, 0, 0, 0.0f, 0.0f, 0.0f); }


void EEComplexUnit::PlaceOnGround(const GE3DPoint& inLocation) { ee_units_cu_more(EE_UNITS_CUM_DO_PLACE_ON_GROUND, this, 0, 0, 0, inLocation.GetX(), inLocation.GetY(), inLocation.GetZ(), NULL, NULL); }

// EEComplexUnit::Step (out of line from ee/EEUnit.h): EEPhysics::UpdateUnits calls it for each unit of gWorld's +0xadc
// deque (provisional name)
void EEComplexUnit::Step()
{
    if (!this->mIsDisabled)
        ee_units_cu_ai_step(this);
    ee_units_uck_call(EE_UNITS_UCK_DO_UPDATE, this->mUnitClass, this, 0, 0, 0, 0.0f);
}

// The sight forwarders (were EESightRings.cpp, 0x20834c..0x208c37: the tile sight is Rust, ee_units tile_sight.rs;
// units round 16 folded the file here)
// Drops one of the player's sight references on the tile; the last one leaves it explored
void RTSTile::RemoveSight(EEPlayer* inPlayer) { ee_units_tile_sight_tile((uintptr_t)&gWorld, kSightTileRemove, 0, (uintptr_t)this, (uintptr_t)inPlayer); }

// Adds a sight reference of the player to the tile; an unexplored tile becomes seen
void RTSTile::AddSight(EEPlayer* inPlayer) { ee_units_tile_sight_tile((uintptr_t)&gWorld, kSightTileAdd, 1, (uintptr_t)this, (uintptr_t)inPlayer); }

// Removes the player's sight from a tile, and its allies' sight when line of sight is shared
void EEPlayer::RemoveSharedSight(RTSTile* inTile) { ee_units_tile_sight_player((uintptr_t)&gWorld, kSightPlayerRemoveShared, 0, 1, (uintptr_t)this, (uintptr_t)inTile, -1, -1); }

// Removes the player's and its sight-sharing allies' sight from the tile at a location
void EEPlayer::RemoveSharedSightAt(const EETileLocation& inLocation) { this->RemoveSharedSight(gWorld.mMap->GetTileAtLocation(inLocation)); }

// Removes only the player's own sight from a tile
void EEPlayer::RemoveOwnSight(RTSTile* inTile) { ee_units_tile_sight_player((uintptr_t)&gWorld, kSightPlayerRemoveOwn, 0, 0, (uintptr_t)this, (uintptr_t)inTile, -1, -1); }

// Removes only the player's own sight from the tile at a location
void EEPlayer::RemoveOwnSightAt(const EETileLocation& inLocation) { this->RemoveOwnSight(gWorld.mMap->GetTileAtLocation(inLocation)); }

// Reveals a tile to the player and, with shared line of sight, to every ally that shares it too
void EEPlayer::AddSharedSight(EETile* inTile, long inX, long inY) { ee_units_tile_sight_player((uintptr_t)&gWorld, kSightPlayerAddShared, 1, 1, (uintptr_t)this, (uintptr_t)inTile, inX, inY); }

// Reveals the tile at a map location to the player and its sight-sharing allies
void EEPlayer::AddSharedSightAt(const EETileLocation& inLocation) { this->AddSharedSight(gWorld.mMap->GetTileAtLocation(inLocation), inLocation.GetX(), inLocation.GetY()); }

// Reveals a tile to the player only (a first sighting adds to statistics series 0x18)
void EEPlayer::AddOwnSight(EETile* inTile, long inX, long inY) { ee_units_tile_sight_player((uintptr_t)&gWorld, kSightPlayerAddOwn, 1, 0, (uintptr_t)this, (uintptr_t)inTile, inX, inY); }

// Reveals the tile at a map location to the player only
void EEPlayer::AddOwnSightAt(const EETileLocation& inLocation) { this->AddOwnSight(gWorld.mMap->GetTileAtLocation(inLocation), inLocation.GetX(), inLocation.GetY()); }

// ---- was EEUnit.cpp (folded, units round 17):
// C:\EEX\Empire Earth\Units\EEUnit.cpp (file name inferred: no __FILE__; the keys "EEUnit-HitPoints"/"EEUnit-Data").
// The unit base: 0x228c4c..0x22a509. Unit flags: the exe's module set. Data: the keys 0x963638/0x963620 (one guard
// byte 0x963630), the vtable 0x447a20.

// Creates a simple unit of inClass for inPlayer at tile (inX, inY)
EEUnit* EEUnit::Create(EEUnitClass* inClass, long inX, long inY, EEPlayer* inPlayer)
{
    EEUnit* theUnit = new EEUnit;
    theUnit->Init(inClass, inX, inY, inPlayer);
    return theUnit;
}

// The unit's position: a complex unit's model's, else the centre of its tile at ground height
void EEUnit::GetPosition(GE3DPoint& outPosition)
{
    if (EEComplexUnit* theComplex = EEUnitCast<EEComplexUnit>(this))
        theComplex->mPhysicalModel.GetLocation().GetPosition(outPosition);
    else
        outPosition = GE3DPoint(this->mTileX + 0.5f, this->mTileY + 0.5f, this->mTile->mHeight);
}

// The unit's model: a complex foundation's is its player's foundation graphic
EEModel* EEUnit::GetModel()
{
    EEComplexUnit* theComplex = EEUnitCast<EEComplexUnit>(this);
    return theComplex != NULL && theComplex->mIsFoundation ? EEGetPlayerClassGraphic(this->GetPlayer(), this->GetUnitClass()) : this->mStats->mModel;
}

bool EEUnit::IsFoundation() { EEComplexUnit* theComplex = EEUnitCast<EEComplexUnit>(this); return theComplex != NULL && theComplex->mIsFoundation; }

// Describe's and DescribeLong's text (their theString; TakeHit's and Kill's locals are the Rust bodies')
static UWideString sEuText;

template <class T> static T* EEEuObject(uint64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }

// The C++ of EEUnit's Rust bodies (ee_units eu_hit.rs, eu_body.rs: EE_UNITS_EU_*; eu_more.rs, eu_describe.rs:
// EE_UNITS_EUM_*, from 200): one statement of the originals each, in their order; inA an object, inB and inC values.
// No preamble reads through the unit: Init and ResetEEUnit run on a unit whose members are not set yet
extern "C" int64_t ee_units_eu_host(int32_t inOp, void* inUnit, uint64_t inA, int64_t inB, int64_t inC)
{
    EEUnit* theUnit = static_cast<EEUnit*>(inUnit);
    EEUnit* theOther = inA != 0 ? EEEuObject<EEUnit>(inA) : theUnit;
    EEComplexUnit* theComplex = theUnit->mComplexUnit;
    const int64_t* theArgs = EEEuObject<const int64_t>((uint64_t)inB);
    switch (inOp) {
    case EE_UNITS_EU_PART_TAKE_HIT: EEEuObject<EEComplexUnit>(inA)->TakeHit(EEEuObject<EEUnit>((uint64_t)theArgs[0]), (long)theArgs[1], (unsigned long)theArgs[2], (long)theArgs[3]); return 0;
    case EE_UNITS_EU_SPARKS: gWorld.mEffectManager->CreateUnitEffect(theUnit, theUnit->mUnitClass->mImpactSparksEffect, NULL, false, 0, 0); return 0;
    case EE_UNITS_EU_BLOOD: gWorld.mEffectManager->CreateUnitEffect(theUnit, theUnit->mUnitClass->mImpactBloodEffect, NULL, false, 0, 0); return 0;
    case EE_UNITS_EU_APPLY_MODIFIERS: ee_screens_ael_apply_modifiers(&theComplex->mAffectingAreaEffects, 1, &EEEuObject<long>(inA)[0], &EEEuObject<long>(inA)[1], theComplex); return 0;
    case EE_UNITS_EU_SHOOTS_TRACERS: return theOther->mUnitClass->mShotEffect != NULL && theOther->mUnitClass->mShotEffect->mKind == kEffect3DTracers;
    case EE_UNITS_EU_DAMAGE_TAKEN: ee_units_player_damage_taken(dynamic_cast<EEPlayer*>(theUnit->mPlayer), (unsigned long)inB, (long)inC, theUnit); return 0;
    case EE_UNITS_EU_HAS_UNITS_STATE: return gWorld.mPlayers[inB] != NULL && gWorld.mPlayers[inB]->mComputerPlayer != NULL && gWorld.mPlayers[inB]->mComputerPlayer->mUnitsState != NULL;
    case EE_UNITS_EU_ADD_ATTACK_EVENT: dynamic_cast<EEPlayer*>(theUnit->mPlayer)->mEvents.AddPlayerEvent(EETileLocation(theUnit->mTileX, theUnit->mTileY), EETileLocation((long)inB, (long)inC), 1, dynamic_cast<EEPlayer*>(theUnit->mPlayer), -1, false); return 0;
    case EE_UNITS_EU_DAMAGE_EFFECT_FORMULA: return EECombatDamageEffect(EeCombatDamageEffectIn{(int32_t)theUnit->mHitPoints, (int32_t)inB, (int32_t)theUnit->mStats->mMaxHitPoints, EEEuObject<EEGraphicEffect>(inA)->GetParam2()});
    case EE_UNITS_EU_EFFECT_ON_SELF: gWorld.mEffectManager->CreateUnitEffect(theUnit, EEEuObject<EEGraphicEffect>(inA), NULL, false, 0, 0); return 0;
    case EE_UNITS_EU_GATE_EFFECT_LINKED: gWorld.mEffectManager->CreateUnitEffect(EEUnitClassOfKind<EE_CLASS_KIND_GATE>(theUnit->mUnitClass)->GetLastLinked(theUnit->mComplexUnit), theUnit->mUnitClass->mDamageEffect, NULL, false, 0, 0); return 0;
    case EE_UNITS_EU_GATE_EFFECT_CARRIER: gWorld.mEffectManager->CreateUnitEffect(EEUnitClassOfKind<EE_CLASS_KIND_GATE>(theUnit->mUnitClass)->GetLastLinkedCarrier(theUnit->mComplexUnit), theUnit->mUnitClass->mDamageEffect, NULL, false, 0, 0); return 0;
    case EE_UNITS_EU_STATS_RESET: ::gWorld.mPlayers[inB]->mSavedGroups.Reset((long)inC, 1); return 0;
    case EE_UNITS_EU_ICBM_EXPLOSION: gWorld.mEffectManager->CreateUnitEffect(theUnit, EEGraphicEffect::Get(kGraphicEffectAircraftExplosion), NULL, false, 0, 0); return 0;
    case EE_UNITS_EU_MINIMAP_PING: gMiniMap->Ping(GE2DPoint((float)theUnit->mTileX, (float)theUnit->mTileY)); return 0;
    case EE_UNITS_EU_SELECTED: return ee_units_group_contains(theUnit->mPlayer->mSelectedGroup, theComplex);
    case EE_UNITS_EU_POST_424: ee_screens_ui_post_icon_bar_once(gUserInterface); return 0;
    // eu_body.rs's
    case EE_UNITS_EU_ADD_OFF_MAP: theUnit->mPlayer->AddOffMapUnit(theUnit); return 0;
    case EE_UNITS_EU_REMOVE_OFF_MAP: ee_units_off_map(theUnit->mPlayer->mLists, 1, (int64_t)(uintptr_t)(void*)static_cast<RTSUnit*>(theUnit), 0, 0, 0); return 0;
    case EE_UNITS_EU_MINIMAP_MOVE: ee_gamecpp_minimap_move_unit(gMiniMap, theUnit, theUnit->mTileX, theUnit->mTileY, (long)inB, (long)inC); return 0;
    case EE_UNITS_EU_INFLUENCE_REMOVE: ee_cp_influence_unit(gWorld.mInfluenceTable->mTable, false, (uint64_t)(uintptr_t)theUnit, (int32_t)theUnit->mTileX, (int32_t)theUnit->mTileY); return 0;
    case EE_UNITS_EU_INFLUENCE_ADD: ee_cp_influence_unit(gWorld.mInfluenceTable->mTable, true, (uint64_t)(uintptr_t)theUnit, (int32_t)((long)inB), (int32_t)((long)inC)); return 0;
    case EE_UNITS_EU_ACTIVATE_COMPLEX: ee_gamecpp_world_activate(theComplex); return 0;
    case EE_UNITS_EU_RESORT: ee_gamecpp_world_resort(theUnit); return 0;
    case EE_UNITS_EU_HAS_DOPPELGANGER: return gDoppelgangerManager.GetDoppelganger(EEEuObject<EETile>(inA), theUnit, theUnit->mPlayer->mPlayerID) != NULL;
    case EE_UNITS_EU_DOPPELGANGER_TILE_SHOWN: ee_units_dm_body(EE_UNITS_DM_DO_TILE_SHOWN, EEEuObject<EETile>(inA), theUnit->mTileX, theUnit->mTileY, (int64_t)(uintptr_t)theUnit->mPlayer); return 0;
    case EE_UNITS_EU_DEATH_EFFECT: gWorld.mEffectManager->CreateUnitEffect(theUnit, theUnit->mUnitClass->mDeathEffect, NULL, 0, 0, 0); return 0;
    case EE_UNITS_EU_DEATH_SOUND_PARAMETERS: ee_units_uck_sound(theUnit->mUnitClass, theUnit, theUnit->mStats->mDeathSound, &EEEuObject<float>(inA)[0], &EEEuObject<float>(inA)[1], &EEEuObject<float>(inA)[2]); return 0;
    case EE_UNITS_EU_DEATH_SOUND_PLAY: gSoundManager->Play(theUnit->mStats->mDeathSound->mSampleID, EEEuObject<float>(inA)[0], EEEuObject<float>(inA)[1], EEEuObject<float>(inA)[2], theUnit->mStats->mDeathSound->mLooping, NULL); return 0;
    case EE_UNITS_EU_CAMERA_UNIT_IS_THIS: return EEUnitHandleResolved<EEUnit>(ee_app_camera_unit((uint32_t)inB)) == theUnit;
    case EE_UNITS_EU_CLEAR_CAMERA_UNIT: ee_screenscpp_camera_clear_unit_a(); return 0;
    case EE_UNITS_EU_CLEAR_CAMERA_UNIT_B: ee_screenscpp_camera_clear_unit_b(); return 0;
    case EE_UNITS_EU_UNIT_TAKEN: ee_units_player_unit_taken(theUnit->mPlayer, theUnit, inB != 0); return 0;
    case EE_UNITS_EU_TILE_VISIBLE: return gWorld.mMap->GetTile((long)inB, (long)inC)->IsVisibleTo(theUnit->GetPlayer());
    case EE_UNITS_EU_CONTINENT_AT: return (uint64_t)(uintptr_t)gContinentManager.GetContinentAt(theUnit);
    case EE_UNITS_EU_CONTINENT_CATEGORY: return EEEuObject<EEAIContinent>(inA)->GetCategory();
    case EE_UNITS_EU_MAP_SIZE: return inB == 0 ? (int64_t)gMapWidth : (int64_t)gMapHeight;
    case EE_UNITS_EU_CONTINENT_ID: return gContinentManager.GetContinentID((long)inB, (long)inC);
    case EE_UNITS_EU_CONTINENT_BY_ID: return (uint64_t)(uintptr_t)gContinentManager.GetContinentByID((unsigned short)inB);
    case EE_UNITS_EU_KILL_UNIT: ee_rts_player_kill_unit(theUnit->mPlayer, static_cast<RTSUnit*>(theUnit), false); return 0;
    // eu_more.rs's
    case EE_UNITS_EUM_SHUTDOWN: return ee_util_shutdown_in_progress();
    case EE_UNITS_EUM_CLEARING: return gWorld.mClearing;
    case EE_UNITS_EUM_POST_UNLOAD: gDataPreLoading->PostUnloadUnitClass(theUnit->mPlayer->mPlayerID, theUnit->mUnitClass->mUnitType); return 0;
    case EE_UNITS_EUM_UNLOAD_MEDIA: theUnit->mPlayer->UnloadUnitClassMedia(theUnit->mUnitClass->mUnitType); return 0;
    case EE_UNITS_EUM_DEACTIVATE: ee_gamecpp_world_deactivate(theUnit->mComplexUnit); return 0;
    case EE_UNITS_EUM_RTS_INVALIDATE: ee_rts_unit_invalidate(theUnit); return 0;
    case EE_UNITS_EUM_INITIALIZE: theUnit->Initialize((long)inB); return 0;
    case EE_UNITS_EUM_FOREST: return EEObj(gContinentManager.GetForestAt(theUnit));
    case EE_UNITS_EUM_FOREST_DUE: return EEEuObject<EEAIForest>(inA)->GetNextRenewal() <= gPhysics->mGameTime;
    case EE_UNITS_EUM_FOREST_TILES: return EEEuObject<EEAIForest>(inA)->GetNumTiles();
    case EE_UNITS_EUM_RANDOM: return gPhysics->GetRandom((long)inB, (long)inC);
    case EE_UNITS_EUM_REGROW: EEEuObject<EEAIForest>(inA)->RegrowTrees(U2DPoint<long>(theUnit->mTileX, theUnit->mTileY), (long)inB, (long)inC); return 0;
    case EE_UNITS_EUM_SET_NEXT_RENEWAL: EEEuObject<EEAIForest>(inA)->SetNextRenewal((long)inB); return 0;
    case EE_UNITS_EUM_SET_CLASS_MEDIA: theUnit->mPlayer->SetUnitClassMedia(theUnit->mUnitClass->mUnitType, 0x7f); return 0;
    case EE_UNITS_EUM_POST_LOAD: gDataPreLoading->PostLoadUnitClass(theUnit->mPlayer->mPlayerID, theUnit->mUnitClass->mUnitType); return 0;
    case EE_UNITS_EUM_DEREFERENCE_LAST_ATTACKER: static_cast<EEComplexUnit*>(theUnit)->mLastAttacker->Dereference(); return 0;
    case EE_UNITS_EUM_RTS_RESET: theUnit->Reset(); return 0;
    case EE_UNITS_EUM_FREE_NODE: theUnit->FreeNode(); return 0;
    case EE_UNITS_EUM_DELETE: delete theUnit; return 0;
    // eu_describe.rs's (sEuText: the originals' theString)
    case EE_UNITS_EUM_TEXT_NEW: sEuText = UWideString(); return 0;
    case EE_UNITS_EUM_TEXT_RTS_DESCRIBE: sEuText += ee_rts_unit_describe(theUnit, false); return 0;
    case EE_UNITS_EUM_TEXT_APPEND: *EEEuObject<UWideString>(inA) += sEuText; return 0;
    case EE_UNITS_EUM_TEXT_RESOURCE: sprintf(sEuText, "res %ld / %ld:", theUnit->mResourceType, theUnit->mResourceAmount); return 0;
    case EE_UNITS_EUM_TEXT_OBJECT: sprintf(sEuText, "obj %ld:", theUnit->mUnitClass->mUnitType); return 0;
    case EE_UNITS_EUM_TEXT_HIT_POINTS: sprintf(sEuText, "hp %ld:", theUnit->mHitPoints); return 0;
    case EE_UNITS_EUM_TEXT_SIMPLE: sprintf(sEuText, "\n======] SIMPLE UNIT [======\n"); return 0;
    case EE_UNITS_EUM_TEXT_RTS_DESCRIBE_LONG: sEuText += ee_rts_unit_describe(theUnit, true); return 0;
    case EE_UNITS_EUM_TEXT_CLASS: sprintf(sEuText, "Object Type and Name: %ld, %s\n", theUnit->mUnitClass->mUnitType, (const char*)theUnit->mUnitClass->mName); return 0;
    case EE_UNITS_EUM_TEXT_RESOURCE_LONG: sprintf(sEuText, "Resource Type/Amount:%ld / %ld\n", theUnit->mResourceType, theUnit->mResourceAmount); return 0;
    case EE_UNITS_EUM_TEXT_HEALTH: sprintf(sEuText, "Health: %ld / %ld (%.2f%%)\n", theUnit->mHitPoints, theUnit->mStats->mMaxHitPoints, (float)theUnit->mHitPoints / (float)theUnit->mStats->mMaxHitPoints); return 0;
    default: return 0;
    }
}


// out of line from ee/EEUnit.h (its Rust function headers stay out of it)
// EEUnit's, then RTSUnit's (0x23d909): an RTSUnit again (ee/EEUnitKind.h), asserts it was invalidated, out of the
// unit store (it reads this object's records: none outlives it), the tile node deleted
EEUnit::~EEUnit()
{
    ee_units_eu_more(EE_UNITS_EUM_DO_DESTROY, this, NULL, 0, 0);
    this->mObjectKind.mValue = 0;
    ESVERIFY_AT(this->mIsValid == false, 62);
    ee_units_store_remove_object((uint64_t)(uintptr_t)this);
    delete this->mTileNode;
}
void EEUnit::Remove(bool inUnloadInBackground) { ee_units_eu_more(EE_UNITS_EUM_DO_REMOVE, this, NULL, inUnloadInBackground, 0); }
bool EEUnit::UpdateHidden() { return ee_units_update_hidden((uint64_t)(uintptr_t)this); }
void EEUnit::TakeHit(EEUnit* inAttacker, long inDamage, unsigned long inPlayerNumber, long inMode) { ee_units_eu_take_hit(this, inAttacker, inDamage, (uint32_t)inPlayerNumber, inMode); }
// the slots by kind (ee_sim units unit_calls.rs; RTSUnit's in RTSUnit.cpp)
void EEUnit::SightOn(unsigned long inX, unsigned long inY) { ee_units_unit_call(EE_UNITS_VC_SIGHT_ON, this, inX, inY, 0, 0); }
void EEUnit::SightOff(unsigned long inX, unsigned long inY) { ee_units_unit_call(EE_UNITS_VC_SIGHT_OFF, this, inX, inY, 0, 0); }
void EEUnit::SightMoved(unsigned long inOldX, unsigned long inOldY, unsigned long inNewX, unsigned long inNewY) { ee_units_unit_call(EE_UNITS_VC_SIGHT_MOVED, this, inOldX, inOldY, inNewX, inNewY); }
void EEUnit::OutOfSynchDump(FILE* inFile, unsigned long inFlags) { ee_units_unit_call(EE_UNITS_VC_OUT_OF_SYNCH_DUMP, this, (int64_t)(uintptr_t)inFile, inFlags, 0, 0); }
bool EEUnit::IsPassableBy(EEComplexUnit* inUnit) { return ee_units_unit_call(EE_UNITS_VC_IS_PASSABLE_BY, this, (int64_t)(uintptr_t)inUnit, 0, 0, 0) != 0; }
long EEUnit::GetChecksum(unsigned long inFlags) { return (long)ee_units_unit_call(EE_UNITS_VC_GET_CHECKSUM, this, inFlags, 0, 0, 0); }
EETileCoordinate EEUnit::FindAreaTile(bool inFlag, long inRange) { return EEUnpackTile(ee_units_unit_call(EE_UNITS_VC_FIND_AREA_TILE, this, inFlag, inRange, 0, 0)); }
void EEUnit::Kill(bool inKilled, bool inKeepResearch, bool inOther) { ee_units_unit_call(EE_UNITS_VC_KILL, this, inKilled | inKeepResearch << 1 | inOther << 2, 0, 0, 0); }
void EEUnit::LoadMedia(bool inIsFoundation) { ee_units_unit_call(EE_UNITS_VC_LOAD_MEDIA, this, inIsFoundation, 0, 0, 0); }
long EEUnit::FinishLoad(long inMajorVersion, long inMinorVersion) { return (long)ee_units_unit_call(EE_UNITS_VC_FINISH_LOAD, this, inMajorVersion, inMinorVersion, 0, 0); }
EEUnit::EEUnit() { ee_rts_unit_construct(this); ee_units_eu_more(EE_UNITS_EUM_DO_CONSTRUCT, this, NULL, 0, 0); }   // RTSUnit's body, then EEUnit's
bool EEUnit::CanGather(EEUnit* inUnit, long inX, long inY, bool inIsVisible, bool inIgnoreAmount) { return ee_units_eu_can_gather(this, inUnit, inX, inY, inIsVisible, inIgnoreAmount) != 0; }
void EEUnit::Init(EEUnitClass* inClass, long inX, long inY, EEPlayer* inPlayer) { ee_units_eu_more(EE_UNITS_EUM_DO_INIT_AT, this, inClass, (int64_t)(uint32_t)inX | (int64_t)((uint64_t)(uint32_t)inY << 32), (int64_t)(uintptr_t)inPlayer); }
void EEUnit::Init(EEUnitClass* inClass, EEPlayer* inPlayer) { ee_units_eu_more(EE_UNITS_EUM_DO_INIT_COMPLEX, this, inClass, 0, (int64_t)(uintptr_t)inPlayer); }
void EEUnit::SetHitPoints(long inHitPoints) { ee_units_eu_body(EE_UNITS_EU_DO_SET_HIT_POINTS, this, inHitPoints, 0, 0); }
void EEUnit::MoveTo(long inX, long inY, bool inUpdateTiles) { ee_units_eu_body(EE_UNITS_EU_DO_MOVE_TO, this, inX, inY, inUpdateTiles); }

// ---- was EEGhostUnit.cpp (folded, units round 17):
// C:\EEX\Empire Earth\Units\EEGhostUnit.cpp (file name inferred: no __FILE__; the class name). A unit placed but not yet
// built (RTTI EEGhostUnit, vtable 0x446ef4): 0x20360e..0x20560c. Unit flags: the exe's module set. No init chain.

#if defined(__clang__)
#pragma clang diagnostic ignored "-Winvalid-offsetof"
#endif
bool gGhostUnitsChanged;                    // 0x563240 (.bss after EEComplexUnit's, before EEGoalQueueContainer's; ee/EEGhostUnit.h)

extern GEViewport gViewport;

// ghost_view.rs reads and stores the ghost's record at the ghost's address (its first base, no vtable)
static const bool sGhostFieldsChecked = (reinterpret_cast<uintptr_t>(static_cast<EeUnitsGhostFields*>(reinterpret_cast<EEGhostUnit*>(0x1000))) == 0x1000) || (ESVerify(__FILE__, __LINE__, "the ghost's record is at its start"), false);

template <class T> static T* EEGhostObject(uint64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }

// Replaces the placement ghosts with one wall ghost per planned tile, shaped by its corner and set on the ground
// (free function; whether it was static is not known) (provisional name)
void EEBuildWallGhosts(std::vector<EETileCoordinate>& inTiles, std::vector<long>& inCorners,
                long inTechnology, EEPlayer* inPlayer, float inRotation)
{
    EeUnitsGhostWalls theArgs = {&inTiles, &inCorners, inTechnology, inPlayer, inRotation};
    ee_units_ghost_build_walls(&theArgs);   // ghost_make.rs
}

// Moves the placement ghosts under the cursor and rechecks where each can be placed; an airport turns
// to its facing quarter with its runways behind it, farm ghosts take their slots
void EEPreviewPlacement(const GE2DPoint& inLocation) { ee_units_ghost_body(EE_UNITS_GHOST_DO_PREVIEW_PLACEMENT, NULL, &inLocation, NULL); }  // ghost_body.rs

// ghost_scratch_view.rs keeps the scratch values (the gate preview's tiles, the turned transformation, the checksum
// text): it reads mTransformation right after the record and the checksum's Rust set after its vtable pointer
static_assert(offsetof(EEGhostUnit, mTransformation) == sizeof(EeUnitsGhostFields), "the transformation follows the record");
static_assert(offsetof(ESChecksum, mRust) == 0, "the checksum is its set pointer (no vtable)");

// The C++ of EEGhostUnit's Rust bodies (ee_units ghost_body.rs; EE_UNITS_GHOST_*): one statement of the originals
// each, in their order; inGhost the ghost acted on, inA an object or a value, inB and inC values (floats as bits)
extern "C" int64_t ee_units_ghost_host(int32_t inOp, void* inGhost, uint64_t inA, int64_t inB, int64_t inC)
{
    EEGhostUnit* theGhost = static_cast<EEGhostUnit*>(inGhost);
    EEMap* theMap = gWorld.GetMap();
    EEUnit* theUnit = EEGhostObject<EEUnit>(inA);
    RTSTileUnitNode* theNode = EEGhostObject<RTSTileUnitNode>(inA);
    const GE2DPoint* theLocation = EEGhostObject<const GE2DPoint>(inA);
    switch (inOp) {
    case EE_UNITS_GHOST_CAN_PLACE_AT: return EECanPlace(theGhost->mPlayer, theGhost->mUnitClass->GetUnitType(), EEGhostObject<GE3DPoint>(inA), (long)inB, (long)inC, 0, 0);
    case EE_UNITS_GHOST_TILE_TERRAIN: return theMap->GetTile((long)inB, (long)inC)->mTerrainType;
    case EE_UNITS_GHOST_TERRAIN_Z: return UFloatBits(theMap->mTerrainMesh.GetZ((long)inB, (long)inC));
    case EE_UNITS_GHOST_NODE_IN_SET: return theNode->mUnit != NULL && gUnitSetManager.Contains(theNode->mUnit->mUnitClass->GetUnitType(), theGhost->mUnitSet);
    case EE_UNITS_GHOST_IS_EDGE_TILE: return theMap->IsEdgeTile((long)inB, (long)inC);
    case EE_UNITS_GHOST_HAS_AREA_EFFECT_3: return gAEManager.HasAreaEffect2(3, (long)inB, (long)inC, theGhost->mPlayer->mPlayerID);
    case EE_UNITS_GHOST_LOCK_ENTER: gWorld.mGhostUnitsLock->Enter(); return 0;
    case EE_UNITS_GHOST_LOCK_LEAVE: gWorld.mGhostUnitsLock->Leave(); return 0;
    case EE_UNITS_GHOST_VIEW_CONTAINS: return gViewport.GetViewRectangle().Contains(*theLocation);
    case EE_UNITS_GHOST_SET_CHANGED: gGhostUnitsChanged = inB != 0; return 0;
    case EE_UNITS_GHOST_POINT_UNIT_OR_TILE: return EEPointUnitOrTile(*theLocation, *EEGhostObject<EETile*>((uint64_t)inB), *EEGhostObject<GE3DPoint>((uint64_t)inC), true);
    case EE_UNITS_GHOST_GET_MODEL: theGhost->GetModel(); return 0;
    case EE_UNITS_GHOST_AIRPORT_TILE_SIZE: return EEUnitClassOfKind<EE_CLASS_KIND_BUILDING>(gUnitClassTable[kUnitTypeAirport])->GetTileSize();
    case EE_UNITS_GHOST_IS_LAND_BUILDING: return theGhost->mUnitClass->IsLandBuilding();
    case EE_UNITS_GHOST_LOCATION_TO_TILE: theGhost->mUnitClass->LocationToTile(*EEGhostObject<GE3DPoint>(inA), theGhost->mTileX, theGhost->mTileY); return 0;
    case EE_UNITS_GHOST_PICK_UNIT: return (uint64_t)(uintptr_t)gUnitPicker.PickUnit(*theLocation, 0);
    case EE_UNITS_GHOST_POINT_TILE_XY: EEPointUnitOrTileXY(*theLocation, *EEGhostObject<EETile*>((uint64_t)inB), EEGhostObject<long>((uint64_t)inC)[0], EEGhostObject<long>((uint64_t)inC)[1], true); return 0;
    case EE_UNITS_GHOST_UNIT_DEREFERENCE: theUnit->Dereference(); return 0;
    case EE_UNITS_GHOST_MESH_Z: return UFloatBits(theMap->mTerrainMesh.GetMeshZ(UBitsFloat((uint32_t)(inB)), UBitsFloat((uint32_t)(inC))));
    // ghost_make.rs's
    case EE_UNITS_GHOST_CLEAR_GHOSTS: ee_gamecpp_world_clear_ghosts(&gWorld); return 0;
    case EE_UNITS_GHOST_NEW: return (uint64_t)(uintptr_t)new EEGhostUnit(EEGhostObject<EEUnitClass>(inA)->GetUnitType(), EEGhostObject<EEPlayer>((uint64_t)inB), inC != 0);
    case EE_UNITS_GHOST_FARM_TYPE: return EEGetFarmType(EEGhostObject<EEPlayer>(inA));
    case EE_UNITS_GHOST_GATE_CLASS: return (uint64_t)(uintptr_t)EEUnitClassOfKind<EE_CLASS_KIND_GATE>(EEGhostObject<EEUnitClass>(inA));
    case EE_UNITS_GHOST_TILES_SIZE: return (int64_t)EEGhostObject<std::vector<EETileCoordinate> >(inA)->size();
    case EE_UNITS_GHOST_TILES_AT: return inC == 0 ? (*EEGhostObject<std::vector<EETileCoordinate> >(inA))[(size_t)inB].GetX() : (*EEGhostObject<std::vector<EETileCoordinate> >(inA))[(size_t)inB].mY;
    case EE_UNITS_GHOST_RAISED_CORNERS: return gWorld.GetMap()->GetNumRaisedCorners((long)inB, (long)inC);
    case EE_UNITS_GHOST_CORNER_AT: return (*EEGhostObject<std::vector<long> >(inA))[(size_t)inB];
    // ghost_more.rs's
    case EE_UNITS_GHOST_M_FREE_CAMERA: return gFreeCamera;
    case EE_UNITS_GHOST_M_SET_CLASS_MEDIA: theGhost->mPlayer->SetUnitClassMedia((long)inB, 0x7f); return 0;
    case EE_UNITS_GHOST_M_POST_LOAD: gDataPreLoading->PostLoadUnitClass(EEGhostObject<EEPlayer>(inA)->mPlayerID, (long)inB); return 0;
    case EE_UNITS_GHOST_M_POST_UNLOAD: gDataPreLoading->PostUnloadUnitClass(theGhost->mPlayer->mPlayerID, theGhost->mUnitClass->GetUnitType()); return 0;
    case EE_UNITS_GHOST_M_UNLOAD_CLASS_MEDIA: theGhost->mPlayer->UnloadUnitClassMedia(theGhost->mUnitClass->GetUnitType()); return 0;
    case EE_UNITS_GHOST_M_READ_ULONG: return EEGhostObject<FSFile>(inA)->Read(*EEGhostObject<unsigned long>((uint64_t)inB));
    case EE_UNITS_GHOST_M_WRITE_ULONG: return EEGhostObject<FSFile>(inA)->Write((unsigned long)inB);
    case EE_UNITS_GHOST_M_WRITE_PLAYER_ID: return EEGhostObject<FSFile>(inA)->Write(theGhost->mPlayer->GetPlayerID());
    case EE_UNITS_GHOST_M_START_FRAME: return theGhost->GetModel()->mStartFrames[inB];
    case EE_UNITS_GHOST_M_CLASS_NAME: return (uint64_t)(uintptr_t)(const char*)theGhost->mUnitClass->mName;
    default: return 0;
    }
}

// ---- was EECombatGoals.cpp (folded, units round 17):
// New (port): the plain reads of the goals' and shots' trigger tests and of the goals' steps (ee/EECombatGoals.h;
// rust/crates/ee_sim/src/combat/goals.rs; docs/RUST_PLAN.md R5b.2, sixth round), the hosts of the Rust tests and steps
// (each lazy read and each operation the original's statement), and their CBTC/CBGS capture records.
// Every read here is a field or a trivial accessor: no side effect, no random draw, nothing the test would not
// survive reading early; a missing unit, target, player or class leaves its fields 0.

extern EEToHitTable gToHitTable;           // 0x5318e8 (Empire Earth.cpp; as EECPAttackSubGroupUnit.cpp declares it)

// ---- the hosts of ee_combat's trigger tests and steps

// The trigger tests and the steps of the combat goals (EECombatCondition, EECombatStep: ee/EECombatGoals.h): their
// records, lazy reads, heal facing fallback and CBGS record are ee_sim combat cg_goal.rs over ee_combat's goals.rs;
// each C++ statement they ask is one case here

template <class T> static T* EECgObject(int64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }

extern "C" int64_t ee_units_cg_host(int32_t inOp, uint64_t inUnit, uint64_t inA, int64_t inB, int64_t inC, float (*ioF)[4])
{
    switch (inOp) {
    case EE_UNITS_CG_MODEL_PARTS: return (int32_t)EECgObject<EEComplexUnit>((int64_t)inUnit)->GetModel()->GetNumParts();
    case EE_UNITS_CG_HUMAN: return EECgObject<EEComplexUnit>((int64_t)inUnit)->mPlayer != NULL && EECgObject<EEComplexUnit>((int64_t)inUnit)->mPlayer->IsHuman();
    case EE_UNITS_CG_ATTACK_IMPACT: ee_units_unit_set_goal((uint64_t)(uintptr_t)EECgObject<EEComplexUnit>((int64_t)inUnit), (uint64_t)(uintptr_t)(EEUGRust::NewAttackUnit(EECgObject<EEComplexUnit>((int64_t)inUnit), EECgObject<EEUnit>((int64_t)inA), false, false)), 0, (int32_t)0); return 0;
    case EE_UNITS_CG_IN_RANGE_TO_HIT: return EECombatWorld(EE_COMBAT_WORLD_IN_RANGE_TO_HIT, EECgObject<EEComplexUnit>((int64_t)inUnit), EECgObject<EEUnit>((int64_t)inA)) != 0;
    case EE_UNITS_CG_SEEN: return EECombatIsSeenBy(EECgObject<EEUnit>((int64_t)inA), EECgObject<EEComplexUnit>((int64_t)inUnit)->mPlayer, inB != 0);
    case EE_UNITS_CG_GATE_CLOSED: return EECombatIsGateClosed(EECgObject<EEComplexUnit>((int64_t)inUnit), EECgObject<EEUGRust>((int64_t)inA));
    case EE_UNITS_CG_STILL_REACHABLE: return EECombatIsStillReachable(EECgObject<EEComplexUnit>((int64_t)inUnit), EECgObject<EEUGRust>((int64_t)inA));
    case EE_UNITS_CG_ENEMY_IN_RANGE: return EEIsEnemyWithinRange(EECgObject<EEComplexUnit>((int64_t)inUnit));
    case EE_UNITS_CG_MISSILE_CONDITION: return (uint32_t)EECgObject<EEUnitClass>((int64_t)inA)->MissileEvaluateCondition(EECgObject<EEComplexUnit>((int64_t)inUnit), (unsigned long)inB);
    case EE_UNITS_CG_HEAL_IN_RANGE: return EECombatHealInRange(EECgObject<EEComplexUnit>((int64_t)inUnit), EECgObject<EEUnit>((int64_t)inA));
    case EE_UNITS_CG_REPAIRABLE: return EECgObject<EEComplexUnit>((int64_t)inA)->IsRepairable();
    case EE_UNITS_CG_GROUND_IMPACT: return EECgObject<EEUnitClass>((int64_t)inA)->CheckGroundImpact(EECgObject<EEComplexUnit>((int64_t)inUnit));
    case EE_UNITS_CG_WATER_IMPACT: return EECgObject<EEUnitClass>((int64_t)inA)->CheckWaterImpact(EECgObject<EEComplexUnit>((int64_t)inUnit));
    case EE_UNITS_CG_RETARGET_GATE: EECgObject<EEUGRust>((int64_t)inA)->Call(EE_COMBAT_GOAL_RETARGET_GATE); return 0;
    case EE_UNITS_CG_ATTACK_FRAME_SET: return (int32_t)EEGetAttackFrameSet(EECgObject<EEComplexUnit>((int64_t)inUnit));
    case EE_UNITS_CG_SOUND_FRAME: return (int32_t)EECgObject<EEComplexUnit>((int64_t)inUnit)->GetModel()->mSound1Frames[inB];
    // FacesPoint's turret part inC of the unit's model (ee_sim combat cg_query.rs faces_point)
    case EE_UNITS_CG_TURRET_POSITION: memcpy(EECgObject<float>(inB), &(*(EECgObject<EEComplexUnit>((int64_t)inUnit)->GetModel()->mTurretParts.begin() + inC))->mPosition, 3 * sizeof(float)); return 0;
    case EE_UNITS_CG_TURRET_TRANSFORMATION: memcpy(EECgObject<float>(inB), EECgObject<EEComplexUnit>((int64_t)inUnit)->GetModel()->GetTurretPartTransformation((long)inC).mMatrix, 16 * sizeof(float)); return 0;
    }
    return 0;
}

// ---- the host of ee_combat's reads (reads.rs): FindImpactUnit, FacesPoint, IsInReach, IsStillReachable,
// IsGateClosed, EEIsEnemyWithinRange. Every handle an EEUnit* (a player's an EEPlayer*), 0 for none; each read the
// original's expression on it. The unit's plain fields, its stats and the players' tables are ee_combat store.rs's
// reads (the unit store's records, the stats table), never asked here.

namespace {

// the call's unit, goal and class, Attacked's goal and its helper's clone, ApplyHit's unit effect, Attacked's reach tile
// and FireShot's drop point: the record EeUnitsQueryFields (ee_sim combat cg_query.rs; cg_view.rs answers the
// statements on them); Attacked's units near the attacked unit and EEIsSeenBy's footprint tiles stay here
struct EEQueryContext : EeUnitsQueryFields {
    std::vector<EEUnit*> mNear;
    std::vector<EETileCoordinate> mFootprint;
};
// the Rust hosts read the context as the record
static_assert(offsetof(EEQueryContext, mUnit) == 0, "EEQueryContext's record comes first");

template <class T> T* EEObjectOf(int64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }

EEQueryContext* EEQueryContextOf(void* inContext) { return (EEQueryContext*)inContext; }

EEUnit* EEQueryUnit(uint64_t inHandle) { return (EEUnit*)(uintptr_t)inHandle; }

// a handle whose complex members are read (every one the original reads them of is a complex unit)
EEComplexUnit* EEQueryComplex(uint64_t inHandle) { return static_cast<EEComplexUnit*>(EEQueryUnit(inHandle)); }

uint64_t EEQueryHandleOf(const EEUnit* inUnit) { return (uint64_t)(uintptr_t)inUnit; }

// the tag points of a unit's model at its animation (NULL: none)
EETagPointList* EEQueryTags(EEComplexUnit* inUnit) { return inUnit->GetModel()->mTagPoints[inUnit->mAnimation]; }

// (the plain member reads are Rust's: ee_combat query_views.rs)
uint32_t EEQueryRead(void* inContext, int32_t inCode, uint64_t inObject, int32_t inArg)
{
    switch (inCode) {
    case EE_COMBAT_Q_MODEL: return EEQueryComplex(inObject)->mPhysicalModel.GetModel() != NULL;
    case EE_COMBAT_Q_PASSABLE: return EEQueryComplex(inObject)->IsPassableBy(EEQueryContextOf(inContext)->mUnit);
    case EE_COMBAT_Q_UNIT_SET: return gUnitSetManager.Contains(EEQueryUnit(inObject)->mUnitClass->GetUnitType(), (unsigned long)inArg);
    case EE_COMBAT_Q_SIDE_PART: return EEUnitClassOfKind<EE_CLASS_KIND_GATE>(EEQueryUnit(inObject)->GetUnitClass())->IsSidePart(EEQueryUnit(inObject)->mComplexUnit);
    case EE_COMBAT_Q_IGNORED: return EEQueryContextOf(inContext)->mUnit->IsTargetIgnored(EEQueryComplex(inObject), true);
    case EE_COMBAT_Q_DUMMY_HEAD: return EEQueryUnit(inObject) == NULL || RTSDummyHead(EEQueryUnit(inObject)) != NULL;
    case EE_COMBAT_Q_TAG_COUNT: return EEQueryTags(EEQueryComplex(inObject)) != NULL ? (uint32_t)EEQueryTags(EEQueryComplex(inObject))->GetNumTagPoints() : 0;
    // (EE_COMBAT_Q_REGION_COUNT and the region's units: ee_combat reads.rs region_units over the Rust table)
    case EE_COMBAT_Q_DISTANCE_SQUARED: return UFloatBits(EEQueryContextOf(inContext)->mUnit->DistanceSquaredTo(EEQueryComplex(inObject)));
    case EE_COMBAT_Q_MOVES_FREELY: return EEQueryComplex(inObject)->mBehavior->CanMoveFreely(EEQueryComplex(inObject));
    case EE_COMBAT_Q_GOAL_B1C: return EEQueryComplex(inObject)->mGoalState->GetB1C();
    case EE_COMBAT_Q_TURRET_PARTS: return (uint32_t)EEQueryComplex(inObject)->GetModel()->mTurretParts.size();
    case EE_COMBAT_Q_HIGH_TECH_TOOLS:
        return EEGetRules().Epoch(EEQueryUnit(inObject)->mPlayer->mTechnologies->mCurrentEpoch).mHighTechTools;   // epochs.yaml
    // leaves.rs (R5b.2, thirteenth round)
    case EE_COMBAT_Q_WAYPOINTS: return (uint32_t)EEQueryComplex(inObject)->mWaypoints.size();
    case EE_COMBAT_Q_MAX_VELOCITY: return UFloatBits(EEQueryComplex(inObject)->GetMaxVelocity());
    }
    return 0;
}

// (its reads are Rust's: cg_view.rs query_plain_handle, query_context_handle)
uint64_t EEQueryHandle(void* inContext, int32_t inCode, uint64_t inObject, int32_t inArg) { return 0; }

void EEQueryAct(void* inContext, int32_t inCode, uint64_t inObject, int32_t inArg)
{
    switch (inCode) {
    case EE_COMBAT_A_IGNORE: ee_units_cu_small(EE_UNITS_CU_S_DO_IGNORE_TARGET, EEQueryContextOf(inContext)->mUnit, EEQueryComplex(inObject), 0); break;
    }
}

void EEQueryLocation(void* inContext, uint64_t inObject, float (*outRows)[16]) { memcpy(*outRows, EEQueryComplex(inObject)->mPhysicalModel.GetLocation().mMatrix, sizeof(*outRows)); }

int32_t EEQueryIntersects(void* inContext, uint64_t inCandidate, const float (*inLine)[6], int32_t inSegment,
                          uint32_t inLOD, float inScale)
{
    return EEQueryContextOf(inContext)->mUnit->mPhysicalModel.Intersects(&EEQueryComplex(inCandidate)->mPhysicalModel, inSegment ? GE3DLine(GE3DPoint((*inLine)[0], (*inLine)[1], (*inLine)[2]), GEVector((*inLine)[3], (*inLine)[4], (*inLine)[5])) : GE3DLine(), inSegment != 0, inLOD, 1.0f, 1.0f, inScale);
}

// (the footprint tile: ee_sim combat cg_query.rs ee_units_cgq_footprint_tile, which reads the context's first member)
EeCombatQueryHost EEQueryHostOf(EEQueryContext* inContext)
{
    return {inContext, EEQueryRead, EEQueryHandle, EEQueryAct, EEQueryLocation, EEQueryIntersects, ee_units_cgq_footprint_tile};
}

// ---- the operations of ee_combat world.rs (R5b.2, eighth round): each the original's statement on the handles
// (the effects, the one-member stores and the plain reads are Rust's: ee_sim combat/world_views.rs)
uint64_t EEWorldOp(void* inContext, int32_t inCode, uint64_t inObject, uint64_t inOther, EeCombatWorldArgs* ioArgs)
{
    switch (inCode) {
    // (the compound cases are split in Rust, ee_sim combat cg_world.rs: each statement one case here, in order)
    // the reach tests' continent queries: Rust (world_views.rs reach_op)
    case EE_COMBAT_W_OTHER_CONTINENT: return EEQueryComplex(inObject)->IsOnOtherContinentThan(EEQueryComplex(inOther));
    case EE_COMBAT_W_AG_NEW_LOCATION: EEQueryContextOf(inContext)->mAttackedGoal = EEUGRust::NewLocation(EEQueryComplex(inOther)->mPhysicalModel.GetLocation().GetX(), EEQueryComplex(inOther)->mPhysicalModel.GetLocation().GetY(), 0.0f, false, false, false, 0.0f, false, 0); return 0;
    case EE_COMBAT_W_AG_NEW_ATTACK: EEQueryContextOf(inContext)->mAttackedGoal = EEUGRust::NewAttackUnit(EEQueryComplex(inObject), EEQueryComplex(inOther), false, false); return 0;
    case EE_COMBAT_W_AG_SET_GOAL: ee_units_unit_set_goal((uint64_t)(uintptr_t)EEQueryComplex(inObject), (uint64_t)(uintptr_t)(EEQueryContextOf(inContext)->mAttackedGoal), 1, (int32_t)0); return 0;
    case EE_COMBAT_W_NEAR_LIST: return (uint64_t)(uintptr_t)&EEQueryContextOf(inContext)->mNear;
    case EE_COMBAT_W_NEAR_UNIT: return EEQueryHandleOf(EEQueryContextOf(inContext)->mNear[(size_t)(*ioArgs)[0]]);
    case EE_COMBAT_W_CAN_ATTACK_CLASS: return EEQueryComplex(inObject)->CanAttackClass(EEQueryUnit(inOther)->GetUnitClass());
    case EE_COMBAT_W_IS_IGNORED: return EEQueryComplex(inObject)->IsTargetIgnored(EEQueryComplex(inOther), true);
    case EE_COMBAT_W_HELP_CLONE: EEQueryContextOf(inContext)->mHelpGoal = EEQueryContextOf(inContext)->mAttackedGoal->Clone(); return 0;
    case EE_COMBAT_W_HELP_HAS_ACTION: return EEQueryComplex(inObject)->GetClass()->FindAction(EEQueryContextOf(inContext)->mHelpGoal->GetStartAction()) != NULL;
    case EE_COMBAT_W_HELP_SET_GOAL: ee_units_unit_set_goal((uint64_t)(uintptr_t)EEQueryComplex(inObject), (uint64_t)(uintptr_t)(EEQueryContextOf(inContext)->mHelpGoal), 1, (int32_t)0); return 0;
    case EE_COMBAT_W_HELP_START_ACTION: ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, EEQueryComplex(inObject), EEQueryContextOf(inContext)->mHelpGoal->GetStartAction(), 0, 0); return 0;
    case EE_COMBAT_W_DEREFERENCE_LAST_ATTACKER: EEQueryComplex(inObject)->mLastAttacker->Dereference(); return 0;
    case EE_COMBAT_W_SHOT_EFFECT_AT: gWorld.GetEffectManager()->CreateEffect(EEQueryComplex(inObject), static_cast<const GE3DPoint&>(EEQueryContextOf(inContext)->mPoint), EEQueryContextOf(inContext)->mClass->mShotEffect, NULL, 0); return 0;
    // damage.rs (R5b.2, tenth round): ApplyHit, ApplyAreaDamage, ComputeDamage
    case EE_COMBAT_W_DI_ATTACK_FACTOR: return UFloatBits(gToHitTable.GetAttackFactor((long)(*ioArgs)[0], EEQueryUnit(inOther)->mUnitClass, EEQueryComplex(inObject)->mPlayer->GetPlayerID(), EEQueryUnit(inOther)->mPlayer->GetPlayerID()));
    case EE_COMBAT_W_DI_WEAPON_FACTOR: return UFloatBits(gWeaponToHitFactors[EEQueryUnit(inOther)->mUnitClass->mWeapon][(*ioArgs)[0]]);
    case EE_COMBAT_W_RULE_FANATIC_FACTOR: return UFloatBits(EERuleFloat(EEGetRules().mCombat.mFanaticFactor));
    case EE_COMBAT_W_ELEVATION: return UFloatBits(EEQueryContextOf(inContext)->mClass->GetElevationFactor(EEQueryComplex(inObject), EEQueryComplex(inOther)));
    case EE_COMBAT_W_HC_SPECIAL_WEAPON: return (uint64_t)(uintptr_t)gUnitClassTable[kUnitTypeCapitalShipSpecialWeapon];
    case EE_COMBAT_W_HC_UPGRADE: return (uint64_t)(uintptr_t)EEQueryComplex(inObject)->mPlayer->GetUpgrade(EEObjectOf<EEUnitClass>((*ioArgs)[0])->mUnitType);
    case EE_COMBAT_W_HC_UPGRADE_ATTACK: return UFloatBits(EEObjectOf<EEUnitClassUpgrade>((*ioArgs)[0])->GetAttack());
    case EE_COMBAT_W_UE_CREATE: gWorld.mEffectManager->CreateUnitEffect(EEQueryComplex(inObject), EEQueryContextOf(inContext)->mEffect, NULL, false, 0, 0); return 0;
    case EE_COMBAT_W_TAKE_HIT: EEQueryUnit(inObject)->TakeHit(EEQueryComplex(inOther), (long)(*ioArgs)[0], EEQueryComplex(inOther)->mPlayer->GetPlayerID(), 1); return 0;
    case EE_COMBAT_W_UNIT_DAMAGED: EEQueryUnit(inObject)->mUnitClass->UnitDamaged(EEQueryUnit(inObject)->GetComplexUnit(), EEQueryComplex(inOther), (long)(*ioArgs)[0]); return 0;
    case EE_COMBAT_W_PATH_START_AT: (long)ee_units_waypoints_start(EEQueryComplex(inObject)->mWaypoints.mList, &(*EEObjectOf<GE3DPoint>((*ioArgs)[0])).mX, &(*EEObjectOf<float>((*ioArgs)[1]))); return 0;
    case EE_COMBAT_W_FOOTPRINT: ee_units_uu_unit_tiles(0, (uint64_t)(uintptr_t)(EEQueryUnit(inObject)), &EEQueryContextOf(inContext)->mFootprint); return EEQueryContextOf(inContext)->mFootprint.size();
    case EE_COMBAT_W_FOOTPRINT_X: return EEQueryContextOf(inContext)->mFootprint[(size_t)(*ioArgs)[0]].mX;
    case EE_COMBAT_W_FOOTPRINT_Y: return EEQueryContextOf(inContext)->mFootprint[(size_t)(*ioArgs)[0]].mY;
    case EE_COMBAT_W_TS_TILE_AT_LOCATION: return (uint64_t)(uintptr_t)::gWorld.mMap->GetTileAtLocation(EETileLocation((long)(*ioArgs)[0], (long)(*ioArgs)[1]));
    case EE_COMBAT_W_TS_TILE: return (uint64_t)(uintptr_t)::gWorld.mMap->GetTile((unsigned long)(*ioArgs)[0], (unsigned long)(*ioArgs)[1]);
    case EE_COMBAT_W_TS_SEEN: return EEObjectOf<EETile>((*ioArgs)[0])->IsSeenBy(EEObjectOf<EEPlayer>((int64_t)inObject));
    case EE_COMBAT_W_TS_VISIBLE: return EEObjectOf<EETile>((*ioArgs)[0])->GetVisibility(EEObjectOf<EEPlayer>((int64_t)inObject)->GetPlayerID()) > 1;
    case EE_COMBAT_W_GOAL_LOCATION_AT: EEQueryComplex(inObject)->mActiveGoal->GetGoalLocation(*EEObjectOf<GE3DPoint>((*ioArgs)[0])); return 0;
    case EE_COMBAT_W_DM_HAS_MODEL: return EEQueryUnit(inObject)->GetModel()->mModel != NULL;
    case EE_COMBAT_W_DM_DEFAULT_POINT: *EEObjectOf<GE3DPoint>((*ioArgs)[0]) = EEQueryUnit(inObject)->GetModel()->mDefaultPoint; return 0;
    }
    return 0;
}

}   // namespace

// The query entry points: ee_sim combat cg_query.rs (the marshalling and the CBQR records) over one C++ context and
// host per call, made here
extern "C" void ee_units_cg_query(uint64_t inUnit, uint64_t inGoal, uint64_t inClass, void* inData,
                                  void (*inBody)(void*, const EeCombatWorldHost*))
{
    EEQueryContext theContext = {{EEQueryComplex(inUnit), EECgObject<EEUnitGoal>((int64_t)inGoal), EECgObject<EEUnitClass>((int64_t)inClass)}};
    EeCombatWorldHost theHost = {EEQueryHostOf(&theContext), EEWorldOp, inClass};
    inBody(inData, &theHost);
}

// (the reads' entry points are inline in ee/EECombatGoals.h)
bool EECombatComputeDamage(int inForm, EEComplexUnit* inUnit, EEUnit* inTarget, float inAttack, long inAmmo, long inWeapon,
                           float inFriendlyFactor, long& outAmount)
{
    return ee_units_cgq_compute_damage(inForm, EEQueryHandleOf(inUnit), EEQueryHandleOf(inTarget), EEObj(inUnit->mUnitClass),
                                       inAttack, inAmmo, inWeapon, inFriendlyFactor, &outAmount);
}

// inline (header-declared; its COMDAT 0x4c7486 followed its first user EEMSetRallyGoal::Execute, in EEMessage.cpp's
// range): the unit can attack inClass: its stats' +0xd8 is positive, and the damage table entry of inClass against this
// class; not inline: other units call it
bool EEComplexUnit::CanAttackClass(EEUnitClass* inClass)
{
    long theTarget;
    unsigned long theAttacker;
    return this->mStats->mAttack > 0.0f && (theTarget = this->mUnitClass->mAmmoType, theAttacker = inClass->mFamily, inClass->CanBeAttacked())
           && EEDamageFactor(theAttacker, theTarget) > 0.0f;
}

// ---- was RTSUnit.cpp (RTSUnit folded into EEUnit, units round 19): C:\EEX\RTS Engine\Units\RTSUnit.cpp (__FILE__
// 0x4ccf20). The lists' bodies are Rust (ee_game rts/units.rs); the shims below are the C++ calls those bodies make.
// New (R5a.4): the unit registry behind EEUnitHandle (ee/EEUnitHandle.h) is Rust (ee_units): a lock-free radix
// tree over the id's bits, so any thread may resolve a handle while another thread inserts a unit or runs its
// last Dereference. Looked up only, never iterated.
RTSUnit* RTSResolveUnitID(uint32_t inUnitID) { return static_cast<RTSUnit*>(ee_rts_unit_resolve(inUnitID)); }


// A handle of a unit without an id resolves to nothing: reported once (such a holder must keep its pointer). The
// typed halves are ee/EEUnitHandle.h's casts.
uint32_t EEUnitHandleID(const RTSUnit* inUnit) { return ee_rts_unit_handle_id(inUnit); }


// Whether a tile chain's link is the world's dummy head (ee/RTSDummyHeader.h)
bool RTSIsDummyHead(const void* inLink) { return inLink == static_cast<const void*>(&gWorld.mUnits); }

// The shims units.rs calls (UnitsCpp: the unit's side)
extern "C" {
RTSDummyUnit* ee_rtsucpp_dummy_head(RTSUnit* inLink) { return RTSDummyHead(inLink); }
RTSUnit** ee_rtsucpp_head_first_slot(RTSDummyUnit* inHead) { return &inHead->mFirst; }
RTSUnitLink* ee_rtsucpp_link_new() { return new RTSUnitLink; }
void ee_rtsucpp_link_delete(RTSUnitLink* inLink) { delete inLink; }
void ee_rtsucpp_store_linked(RTSUnit* inUnit) { ee_units_store_linked((uint64_t)(uintptr_t)inUnit); }
void ee_rtsucpp_store_remove(RTSUnit* inUnit) { ee_units_store_remove_object((uint64_t)(uintptr_t)inUnit); }
void ee_rtsucpp_unregister(RTSUnit* inUnit) { ee_rts_unit_registry(inUnit, inUnit, false); }
void ee_rtsucpp_register(RTSUnit* inUnit) { ee_rts_unit_registry(inUnit, inUnit, true); }
RTSTile* ee_rtsucpp_map_tile(EEMap* inMap, long inX, long inY) { return inMap->GetTile(inX, inY); }
}

// out of line from ee/RTSUnit.h (its Rust function headers stay out of it)
// the slots by kind (ee_sim units unit_calls.rs; RTSUnit's own bodies are the Rust calls the hosts make)
void EEUnit::Invalidate() { ee_units_unit_call(EE_UNITS_VC_INVALIDATE, this, 0, 0, 0, 0); }
void EEUnit::CopyFrom(RTSUnit* inUnit) { ee_units_unit_call(EE_UNITS_VC_COPY_FROM, this, (int64_t)(uintptr_t)inUnit, 0, 0, 0); }
void EEUnit::SightOnHere() { ee_units_unit_call(EE_UNITS_VC_SIGHT_ON_HERE, this, 0, 0, 0, 0); }
void EEUnit::SightOffHere() { ee_units_unit_call(EE_UNITS_VC_SIGHT_OFF_HERE, this, 0, 0, 0, 0); }
void EEUnit::Describe(UWideString& ioString) { ee_units_unit_call(EE_UNITS_VC_DESCRIBE, this, (int64_t)(uintptr_t)&ioString, 0, 0, 0); }
void EEUnit::DescribeLong(UWideString& ioString) { ee_units_unit_call(EE_UNITS_VC_DESCRIBE_LONG, this, (int64_t)(uintptr_t)&ioString, 0, 0, 0); }
void EEUnit::Clear() { ee_units_unit_call(EE_UNITS_VC_CLEAR, this, 0, 0, 0, 0); }
long EEUnit::RepairPointers(unsigned long inMajorVersion, unsigned long inMinorVersion) { return (long)ee_units_unit_call(EE_UNITS_VC_REPAIR_POINTERS, this, inMajorVersion, inMinorVersion, 0, 0); }
void EEUnit::FreeNode() { ee_units_unit_call(EE_UNITS_VC_FREE_NODE, this, 0, 0, 0, 0); }
void EEUnit::LastDereference() { ee_units_unit_call(EE_UNITS_VC_LAST_DEREFERENCE, this, 0, 0, 0, 0); }
void EEUnit::Initialize(long inLinked) { ee_rts_unit_initialize(this, inLinked); }
void EEUnit::Reset() { ee_rts_unit_reset(this); }

// ---- was EEComplexDoppelganger.cpp (units round 19: the doppelgangers without a vtable; folded in): C:\EEX\Empire
// Earth\Units\EEComplexDoppelganger.cpp (file name inferred: no __FILE__; the class name), 0x1f1f19..0x1f57d3 (after
// EEActiveGroup.cpp; EEComplexUnit.cpp follows): a complex unit's doppelganger, then EEComplexUnit's
// Load/FinishLoad/RepairPointers/Save; and EEDoppelgangerManager.cpp's.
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
    case EE_UNITS_DOP_BASE_REPAIR: return 0;   // EEUnit::RepairPointers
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
    case EE_UNITS_DOP_AREA_EFFECTS_CLEAR: ee_screens_ael_clear(&theUnit->mAreaEffects); return 0;
    case EE_UNITS_DOP_AREA_EFFECTS_ITEMS_CLEAR: return 0;   // (after the Clear: empty)
    case EE_UNITS_DOP_IS_AUTO_WAYPOINT_GOAL: return EELocationGoalCast(theGoal) != NULL && EELocationGoalCast(theGoal)->GetIsAutoWaypoint();
    // dop_file.rs's
    // (the fields' reads, writes and copies: Rust over the record, dop_file.rs)
    case EE_UNITS_DOP_WRITE_MODEL_ID: return theFile->Write((long)theDop->mModel->mMediaIndex);
    case EE_UNITS_DOP_MODEL_FOUNDATION: theDop->mModel = EEGetPlayerClassGraphic(theOther->GetPlayer(), EEDopObject<EEUnit>((uint64_t)inB)->mUnitClass); return 0;
    case EE_UNITS_DOP_MODEL_OF: theDop->mModel = theSeen->GetModel(); return 0;
    case EE_UNITS_DOP_MESH_Z: return UFloatBits(::gWorld.mMap->mTerrainMesh.GetMeshZ(UBitsFloat((uint32_t)(inB)), UBitsFloat((uint32_t)(inC))));
    case EE_UNITS_DOP_LOAD_MEDIA: theDop->mModel->LoadMedia(); return 0;
    // dop_load.rs's live state at the first tick
    case EE_UNITS_DOP_MODEL_PARTS_OR_ZERO: return theUnit->GetModel() != NULL ? (int64_t)theUnit->GetModel()->GetNumParts() : 0;
    // dop_more.rs's (the doppelganger's Reset, Clear, RepairPointers; the unit's FinishLoad)
    case EE_UNITS_DOPX_UNLOAD_MODEL: theDop->mModel->UnloadMedia(); return 0;
    case EE_UNITS_DOPX_MEDIA: return (int64_t)(uintptr_t)EEMedia::Get((unsigned long)inB);
    case EE_UNITS_DOPX_LOAD_MEDIA: return EEDopObject<EEModel>(inA)->LoadMedia();
    case EE_UNITS_DOPX_CLAMP_FRAME: theDop->mFrame = min(theDop->mFrame, EEDopObject<EEModel>(inA)->mModel->GetFrameCount() - 1); return 0;
    case EE_UNITS_DOPX_OLD_FOUNDATION: return theUnit->mIsFoundation = theUnit->GetUnitClass()->IsLandBuilding() && theUnit->GetUnitClass()->GetUnitType() != kUnitTypeFarm && !theUnit->mIsBuilt && theUnit->GetHitPoints() == 1;
    case EE_UNITS_DOPX_UNLOAD_CLASS_MEDIA: theUnit->GetPlayer()->UnloadUnitClassMedia(theUnit->GetUnitClass()->GetUnitType()); return 0;
    case EE_UNITS_DOPX_POST_LOAD_CLASS: gDataPreLoading->PostLoadUnitClass(theUnit->GetPlayer()->mPlayerID, theUnit->GetUnitClass()->GetUnitType()); return 0;
    case EE_UNITS_DOPX_BASE_FINISH_LOAD: return ee_units_unit_call(EE_UNITS_VC_FINISH_LOAD | EE_UNITS_VC_AS_UNIT, theUnit, inB, inC, 0, 0);
    default: return 0;
    }
}

// ---- EEDoppelgangerManager.cpp (folded in, units round 16): the doppelganger pools and their tiles, 0x201fd9..0x20360e
// (after EEDoppelganger.cpp; EEGhostUnit.cpp follows). vtable 0x446ed8; the pools' template members,
// EEDoppelganger's/EEComplexDoppelganger's ??_E and the chunk ctors close that unit in first-reference order.
// obj_fields.rs reads a doppelganger's record at its address (units round 19: no vtable); the complex one's
// EEDoppelganger is its first base and its own record follows it
static const bool sDopFieldsChecked = (reinterpret_cast<uintptr_t>(static_cast<EeUnitsDopFields*>(reinterpret_cast<EEDoppelganger*>(0x1000))) == 0x1000
    && reinterpret_cast<uintptr_t>(static_cast<EEDoppelganger*>(reinterpret_cast<EEComplexDoppelganger*>(0x1000))) == 0x1000
    && reinterpret_cast<uintptr_t>(static_cast<EeUnitsComplexDopFields*>(reinterpret_cast<EEComplexDoppelganger*>(0x1000))) == 0x1000 + ((sizeof(EeUnitsDopFields) + alignof(EeUnitsComplexDopFields) - 1) / alignof(EeUnitsComplexDopFields)) * alignof(EeUnitsComplexDopFields))
    || (ESVerify(__FILE__, __LINE__, "the doppelganger's records are at offset 0 and after it"), false);

// EEDoppelganger's bodies that read its unit, the unit's class or its owner (EEDoppelganger.cpp's; the others are
// inline in ee/EEComplexDoppelganger.h): a complex one's model and scale are its record's, a simple one's the owner's
// model of the class and the class's scale
EEModel* EEDoppelganger::GetModel() { return this->mIsComplex ? this->GetComplexDoppelganger()->mModel : this->GetPlayer()->mUnitClassUpgrades[this->mUnit->mUnitClass->mUnitType]->mModel; }

float EEDoppelganger::GetScale() { return this->mIsComplex ? this->GetComplexDoppelganger()->mScale : this->mUnit->mUnitClass->mScale; }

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
    switch (inOp) {
    case EE_UNITS_DM_NEW: return (uint64_t)(uintptr_t)(inB != 0 ? static_cast<EEDoppelganger*>(theManager.mComplexPool.New()) : theManager.mPool.New());
    case EE_UNITS_DM_RESTORABLE: ee_gamecpp_state_doppelganger_push(theDoppelganger); return 0;
    case EE_UNITS_DM_COMPLEX_POOL_DELETE: theManager.mComplexPool.Delete(static_cast<EEComplexDoppelganger*>(theDoppelganger)); return 0;
    case EE_UNITS_DM_POOL_DELETE: theManager.mPool.Delete(theDoppelganger); return 0;
    case EE_UNITS_DM_NUM_DOPPELGANGERS: return (int64_t)theTile->GetNumDoppelgangers();
    case EE_UNITS_DM_DOPPELGANGER_AT: return (uint64_t)(uintptr_t)theTile->mDoppelgangers[(size_t)inB];
    case EE_UNITS_DM_TILE_ADD: theTile->AddDoppelganger(EEDmObject<EEDoppelganger>((uint64_t)inB)); return 0;
    case EE_UNITS_DM_TILE_REMOVE: ee_gamecpp_tile_remove_image(theTile, EEDmObject<EEDoppelganger>((uint64_t)inB)); return 0;
    case EE_UNITS_DM_IS_LAND_BUILDING: return theUnit->mUnitClass->IsLandBuilding();
    case EE_UNITS_DM_MINIMAP_ADD: ee_gamecpp_minimap_doppelganger(gMiniMap, theDoppelganger, EEDmObject<EEUnit>((uint64_t)inB)->mTileX, EEDmObject<EEUnit>((uint64_t)inB)->mTileY, inC != 0, true); return 0;
    case EE_UNITS_DM_IS_WONDER: return EEDmObject<EEComplexUnit>(inA)->GetTechTreeNode() != NULL && EEDmObject<EEComplexUnit>(inA)->GetTechTreeNode()->mData->mKind == 4;
    case EE_UNITS_DM_IS_SEEN_BY: return EECombatIsSeenBy(EEDmObject<EEComplexUnit>(inA), EEDmObject<EEPlayer>((uint64_t)inB), true);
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
