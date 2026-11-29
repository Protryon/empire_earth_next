// C:\EEX\Empire Earth\Units\EEGroup.cpp (file name inferred: no __FILE__). A group of units: 0x205eda..0x20834c.
// port (the groups lane, round 1): the groups are Rust objects (ee_units group_obj.rs: EEGroup, EESavedGroup,
// EESelectedGroup, EEActiveGroup with their path requests and clusters; ee/EEPlayer.h names them). This unit is the
// C++ their bodies call (ee_units_group_host: the reference counts, the formation, the path and continent managers,
// the user interface, the map's outlines, the saved game's path requests), EEGroup::GetFlags and the active groups'
// saved-game entry points.
#include <windows.h>
#include <stdio.h>
#include <string.h>
#include <map>
#include <vector>
#include <algorithm>

#include "lle/LowLevelEngine.h"
#include "lle/GETerrainMesh.h"

#include "ee/EmpireEarth.h"
#include "ee/EEPlayer.h"
#include "ee/EEUnit.h"
#include "ee/RTSWorld.h"
#include "ee/EEWorld.h"
#include "ee/EEFormation.h"
#include "ee/EEAIContinentManager.h"
#include "ee/EEUserInterface.h"
#include "ee/EEMap.h"
#include "ee/EEAEManager.h"
#include "ee/EEAreaEffectTemplate.h"
#include "ee/EESaveGameFiles.h"
#include "ee/EEDoppelgangerManager.h"
#include "ee/EEDatabaseTables.h"
#include <math.h>
#include "lle/U2DSparseArray.h"
#include "ee/EEAIArea.h"
#include "ee/EEAIPathArea.h"
#include "ee/EEAIPathSubSector.h"
#include "ee/EEMapDimensions.h"
#include "ee/EEPhysics.h"
#include "lle/NESynchronousClient.h"
#include "ee/EEClient.h"
#include "ee/EECalamityClass.h"
#include "ee/EEUnitClassKinds.h"   // EEObj
#include "ee/EECombatGoals.h"
#include "ee/EEUGRust.h"
#include "lle/USingleton.h"
#include "ee/EECalamityManager.h"
#include "ee/EEAreaUtilities.h"
#include "lle/U2DPolygon.h"
#include "ee/EETown.h"
#include "ee/EEDoppelganger.h"
#include "ee/EEUnitHost.h"
#include "ee/EECivPowersManager.h"
#include "lle/SESoundManager.h"
#include "ee/EEMedia.h"
#include "ee/EESoundObject.h"
#include "ee/EEGameSound.h"
#include "rust/game/gamecpp.h"
#include "rust/game/screens.h"
#include "rust/sim/units.h"

static_assert(sizeof(GERectangle) == 4 * sizeof(float) && offsetof(U2DRectangle<long>, mBottom) == 0 && offsetof(U2DRectangle<long>, mTop) == 3 * sizeof(long), "GetBounds hands Rust the rectangle's four floats; AREA_OUTLINES reads rectangles as bottom, left, right, top");

// EEAIContinentManager::GetPathAreaIDAt (inline, its out-of-line COMDAT 0x208334 follows this unit's template
// block): the path area's id at inTile, 0 if none. The ternary is unsigned short on both arms.
// not inline: other units call it (VC6 left an out-of-line copy of the inline for them; clang does not)
unsigned short EEAIContinentManager::GetPathAreaIDAt(const EETileLocation& inTile)
{
    EEAIPathArea* theArea = this->GetPathAreaAt(inTile);
    return theArea != NULL ? theArea->GetID() : (unsigned short)0;
}

// Returns the terrain flags every unit in the group shares (ee_units group_obj.rs flags)
EECPASGFlags EEGroup::GetFlags()
{
    EECPASGFlags theResult;
    ee_units_group_flags(this, reinterpret_cast<uint8_t(*)[17]>(theResult.mFlags));
    return theResult;
}

// The active groups in a saved game (save 0.279, EESaveHasActiveGroups; ee_units group_obj.rs save_all, load_all)
void EESaveActiveGroups(FSFile& outFile) { ee_units_groups_save_active(&outFile, &EESaveFilePrimitive); }

long EELoadActiveGroups(FSFile& inFile) { return ee_units_groups_load_active(&inFile, &EESaveFilePrimitive); }

// The groups' host (ee_units group_host.rs; EE_UNITS_GROUP_OP_*): each operation one C++ statement of the original
// bodies
extern "C" int64_t ee_units_group_host(int32_t inOp, uint64_t inA, uint64_t inB, int64_t inC, int64_t inD, EeUnitsGroupIo* io)
{
    EEComplexUnit* theUnit = reinterpret_cast<EEComplexUnit*>(static_cast<uintptr_t>(inA));
    EEFormation* theFormation = reinterpret_cast<EEFormation*>(static_cast<uintptr_t>(inA));
    EEPlayer* thePlayer = reinterpret_cast<EEPlayer*>(static_cast<uintptr_t>(inA));
    EEUnit* theTarget = reinterpret_cast<EEUnit*>(static_cast<uintptr_t>(inB));
    switch (inOp) {
    case EE_UNITS_GROUP_OP_UNIT_REFERENCE: theUnit->Reference();
        return 0;
    case EE_UNITS_GROUP_OP_UNIT_DEREFERENCE: theUnit->Dereference();
        return 0;
    case EE_UNITS_GROUP_OP_WORLD_UNIT: return (int64_t)(uintptr_t)gWorld.GetUnit((long)inC);
    case EE_UNITS_GROUP_OP_FORMATION_NEW: return (int64_t)(uintptr_t)EEFormation::Create((long)inC);
    case EE_UNITS_GROUP_OP_FORMATION_REFERENCE: theFormation->Reference();
        return 0;
    case EE_UNITS_GROUP_OP_FORMATION_DEREFERENCE: theFormation->Dereference();
        return 0;
    case EE_UNITS_GROUP_OP_CONTINENT_OF: return gContinentManager.GetContinentID(theUnit);
    case EE_UNITS_GROUP_OP_CONTINENT_AT: return gContinentManager.GetContinent(EETileCoordinate((long)inC, (long)inD), kAIPathNonSpace);
    case EE_UNITS_GROUP_OP_SUBSECTOR_X: return gContinentManager.GetPathSubSectorAt((long)inC, (long)inD)->GetLocation().GetX();
    case EE_UNITS_GROUP_OP_SUBSECTOR_Y: return gContinentManager.GetPathSubSectorAt((long)inC, (long)inD)->GetLocation().GetY();
    case EE_UNITS_GROUP_OP_MAP_WIDTH: return (int64_t)gMapWidth;
    case EE_UNITS_GROUP_OP_MAP_HEIGHT: return (int64_t)gMapHeight;
    case EE_UNITS_GROUP_OP_INTERFACE: return gUserInterface != NULL;
    case EE_UNITS_GROUP_OP_POST_SAVED_GROUP_DO: gUserInterface->PostRefreshSavedGroup((long)inC);
        return 0;
    case EE_UNITS_GROUP_OP_PATH_AREA_AT: return gContinentManager.GetPathAreaIDAt((long)inC, (long)inD);
    // the path requests (their request, cancel, references, fields, save, load and the loaded ones' waits) and
    // the terrain flags: Rust (group_host.rs over ee_sim::astar request.rs)
    // (SetGroupPathGoals: group_host.rs over waypoints.rs)
    case EE_UNITS_GROUP_OP_CLEAR_BUILD_TARGETS: ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_BUILD_TARGETS, theUnit, 0, 0, 0);
        return 0;
    case EE_UNITS_GROUP_OP_TIME: return (int64_t)(long)TMGetTime();
    case EE_UNITS_GROUP_OP_POST_SELECTION: ee_screens_ui_post_icon_bar_once(gUserInterface);
        return 0;
    // the selection's (selection.rs)
    case EE_UNITS_GROUP_OP_PLAYER_UNIT: return (int64_t)(uintptr_t)thePlayer->GetUnit((long)inC);
    case EE_UNITS_GROUP_OP_DOPPELGANGER: return gDoppelgangerManager.HasDoppelganger(static_cast<EETile*>(theTarget->mTile), theTarget, thePlayer->GetPlayerID());
    case EE_UNITS_GROUP_OP_LOCAL_SELECTION: return gWorld.mExecutingLocalSelection;
    case EE_UNITS_GROUP_OP_PLAY_SOUND: ee_gamecpp_play_for_local(thePlayer, inC == 0 ? theTarget->mStats->GetSelectionSound(-1) : theTarget->mStats->GetAcknowledgeSound(-1));
        return 0;
    case EE_UNITS_GROUP_OP_ACK_DELAY: return (int64_t)(unsigned long)gWorldTable.GetLongValue(kWorldAcknowledgementDelay);
    case EE_UNITS_GROUP_OP_SET_VIEWED_UNIT: thePlayer->mViewedUnit = reinterpret_cast<RTSUnit*>(static_cast<uintptr_t>(inB));
        return 0;
    // RefreshUpgrades' (selection.rs)
    case EE_UNITS_GROUP_OP_UPGRADE_INIT: reinterpret_cast<EEUnitClassUpgrade*>(static_cast<uintptr_t>(inA))->Init();
        return 0;
    case EE_UNITS_GROUP_OP_MAKE_AREA_EFFECTS: ee_units_cu_body(EE_UNITS_CU_DO_MAKE_AREA_EFFECTS, theUnit, 0, 0, 0);
        return 0;
    case EE_UNITS_GROUP_OP_CIVILIZATION_UPGRADES: thePlayer->mCivilization.AddUpgrades(thePlayer->mCivilization.GetPurchasedUpgrades(), thePlayer->GetPlayerID(), false);
        return 0;
    case EE_UNITS_GROUP_OP_CLEAR_AREAS: gWorld.mMap->ClearU1955DC();
        return 0;
    case EE_UNITS_GROUP_OP_AREA_OUTLINES: {
        std::vector<U2DRectangle<long> > theRectangles(static_cast<const U2DRectangle<long>*>(io->list), static_cast<const U2DRectangle<long>*>(io->list) + io->len);
        std::vector<unsigned short> theContinents(static_cast<const unsigned short*>(io->list2), static_cast<const unsigned short*>(io->list2) + io->len);
        gWorld.mMap->BuildAreaOutlines(theRectangles, theContinents);
        return 0;
    }
    case EE_UNITS_GROUP_OP_AREA_EFFECT_RADIUS: io->f = gAEManager.mTemplates[inC]->mRadius;
        return 0;
    // at the first tick (the units are back), before the graph searches are resolved (EEAfterLoadLast)
    case EE_UNITS_GROUP_OP_AFTER_LOAD: EEAfterLoad([inA]() { ee_units_group_restore_saved(reinterpret_cast<void*>(static_cast<uintptr_t>(inA))); });
        return 0;
    }
    return 0;
}

// The active group (was EEActiveGroup.cpp, 0x1ebc47..0x1f1f19; the group is a Rust object, group_obj.rs, its
// bodies ag.rs; units round 16 folded the file here): the active group bodies' host, the speeds a unit reads
// through its group
// Returns the unit's top speed: its active group's value when it is in one, else its stats'
// (was EECPEngineHelpers.cpp's, out of line after its first user there)
float EEComplexUnit::GetMaxVelocity() { return this->mActiveGroup ? this->mActiveGroup->GetMaxVelocity(this) : this->mStats->mMaxVelocity; }

// A unit's stat, or the group's when the group moves together (its mean speed, acceleration, turn speed, turn
// acceleration and their inverses)
float EEActiveGroup::GetMaxVelocity(EEComplexUnit* inUnit) { return this->mFields.mMovesTogether ? this->mFields.mSpeed : inUnit->mStats->GetMaxVelocity(); }

float EEActiveGroup::GetInverseMaxVelocity(EEComplexUnit* inUnit) { return this->mFields.mMovesTogether ? this->mFields.mInverseSpeed : inUnit->mStats->mInverseMaxVelocity; }

// The active group bodies' host (ee_units ag_host.rs; EE_UNITS_AG_*): the group's and its units' reads, the goals'
// constructors and accessors, and every statement with a world effect, each as the original made it
extern "C" int64_t ee_units_ag_host(int32_t inOp, uint64_t inA, uint64_t inB, int64_t inC, int64_t inD, EeUnitsAgIo* io)
{
    EEActiveGroup* theGroup = (EEActiveGroup*)(uintptr_t)inA;
    EEComplexUnit* theUnit = (EEComplexUnit*)(uintptr_t)inA;
    EEUnitGoal* theOther = (EEUnitGoal*)(uintptr_t)inB;
    switch (inOp) {
    // (the goals' kinds, the gather and patrol goals' units, a unit's sphere and the regions' size: ag_host.rs)
    case EE_UNITS_AG_SEND: ee_gamecpp_msg_group_command(static_cast<EEGroup*>(theGroup), (EEUnit*)(uintptr_t)inB, theGroup->GetPlayer()->GetPlayerID(), (long)inC, 0);
        return 0;
    case EE_UNITS_AG_CAP_FACTOR: io->f = gWorldTable.GetFloatValue(kWorldGroupSpeedCapFactor);
        return 0;
    // (EE_UNITS_AG_UNIT's reads, the group's record and members, the units' formation places and special attack,
    // the command type, the cargo count, the map's tiles and their units are Rust's in place: ag_host.rs)
    case EE_UNITS_AG_QUEUED_GOAL: return EEObj(theUnit->GetQueuedGoal((unsigned long)inC));
    case EE_UNITS_AG_QUEUE_GOAL: theUnit->QueueGoal(theOther, (long)inC);
        return 0;
    case EE_UNITS_AG_ADD_TIME: theUnit->mGoalQueues[1].AddTime(1);
        return 0;
    case EE_UNITS_AG_CAN_GET_TO: return gContinentManager.CanGetTo(theUnit, (long)inC, (long)inD);
    case EE_UNITS_AG_CAN_CONVERT: return ee_units_ucp_can_convert(theUnit, (EEComplexUnit*)(uintptr_t)inB, &(*static_cast<bool*>(io->list)));
    case EE_UNITS_AG_CAN_ATTACK_CLASS: return theUnit->CanAttackClass((EEUnitClass*)(uintptr_t)inB);
    case EE_UNITS_AG_HAS_ACTION: return ((EEUnitClass*)(uintptr_t)inA)->FindAction((long)inC) != NULL;
    case EE_UNITS_AG_PASSABLE: return ((EEUnit*)(uintptr_t)inA)->IsPassableBy((EEComplexUnit*)(uintptr_t)inB);
    case EE_UNITS_AG_SEEN_BY: return EECombatIsSeenBy((EEUnit*)(uintptr_t)inA, (EEPlayer*)(uintptr_t)inB, true);
    case EE_UNITS_AG_PRIEST_CONVERT: return EECanPriestConvert(theUnit, (EEComplexUnit*)(uintptr_t)inB);
    // the compound statements' parts (ag_host.rs)
    case EE_UNITS_AG_QUEUE_ADD_ONLY: theUnit->mGoalQueues[(size_t)inC].Add(theOther);
        return 0;
    case EE_UNITS_AG_CALAMITY_COST: return ((EECalamityClass*)(uintptr_t)inA)->GetCost();
    case EE_UNITS_AG_RANDOM: return gPhysics->GetRandom((long)inC, (long)inD);
    case EE_UNITS_AG_TILE_PRESENT: return ::gWorld.mMap->GetTile(UMFloorUnsigned(io->p[0]), UMFloorUnsigned(io->p[1])) != NULL;
    case EE_UNITS_AG_TILE_HEIGHT: io->f = ::gWorld.mMap->GetTile(UMFloorUnsigned(io->p[0]), UMFloorUnsigned(io->p[1]))->GetHeight();
        return 0;
    case EE_UNITS_AG_TILE_TERRAIN: return ::gWorld.mMap->GetTile(UMFloorUnsigned(io->p[0]), UMFloorUnsigned(io->p[1]))->mTerrainType;

    // (the footprint tile, the rectangle's closest point, the goal's location and the new location goal: ag_host.rs)
    }
    return 0;
}

// ---- EEUnitHost.cpp (folded in, units round 16; new in R5b.4 leaf 5): the world calls a Rust decision makes
// (ee_sim units host.rs): a group's units as ids, goals built from a plain record (units by id, resolved through the
// registry) and handed back as opaque handles. Every call runs on the thread that called the decision (the physics
// thread, under the world's write lock). TEST ONLY: the dry host (ee_sim units/dry.rs) answers the same calls
// without acting.
static EEUnit* UnitOf(uint32_t inID) { return EEUnitHandleResolved<EEUnit>(inID); }
static EEComplexUnit* ComplexOf(uint32_t inID) { return EEUnitHandleResolved<EEComplexUnit>(inID); }

// ---- the host's calls ----

// a group as Rust holds it: its EEGroup base (the address group_ids reads)
static EEActiveGroup* ActiveOf(void* inGroup) { return static_cast<EEActiveGroup*>(static_cast<EEGroup*>(inGroup)); }

extern "C" int32_t ee_units_host_random(int32_t inLow, int32_t inHigh)
{
    return (int32_t)gPhysics->GetRandom((long)inLow, (long)inHigh);
}

extern "C" void ee_units_host_play_acknowledgement(void* inPlayer, void* inGroup, int32_t inIndex)
{
    static_cast<EEPlayer*>(inPlayer)->PlayAcknowledgement(ActiveOf(inGroup)->GetUnit(inIndex));
}

extern "C" void ee_units_host_send_group_command(void* inGroup, uint32_t inTarget, void* inPlayer, int32_t inCommand, int32_t inQueue)
{
    ee_gamecpp_msg_group_command(static_cast<EEGroup*>(inGroup), inTarget != 0xffffffffu ? UnitOf(inTarget) : NULL, static_cast<EEPlayer*>(inPlayer)->mPlayerID, (long)(inCommand), (long)(inQueue));
}

extern "C" void ee_units_host_acknowledge_unit(void* inPlayer, uint32_t inUnit)
{
    static_cast<EEPlayer*>(inPlayer)->PlayAcknowledgement(ComplexOf(inUnit));
}

extern "C" void ee_units_host_wall_build(void* inGroup, void* inPieces)
{
    ee_units_uu_build_wall((uint64_t)(uintptr_t)ActiveOf(inGroup), inPieces);   // uu_world.rs build_wall
}

extern "C" void ee_units_host_unload_warning(void* inPlayer, int64_t inX, int64_t inY)
{
    static_cast<EEPlayer*>(inPlayer)->mEvents.AddEvent(U2DPoint<long>((long)inX, (long)inY), 2, static_cast<EEPlayer*>(inPlayer), 0x7c3b, false);
}

extern "C" void ee_units_host_wall_release(void* inPieces)
{
    delete static_cast<std::vector<EEUnit*>*>(inPieces);
}

// ---- EEMBuildUnit, EEMSmartFarmers, EEMCastCalamity (ee_units commands.rs) ----

// the technology's node of the player's tree (NULL: none)
static EETechTreeNode* NodeOf(void* inPlayer, int32_t inTechnology) { return static_cast<EEPlayer*>(inPlayer)->mTechnologies->Get(inTechnology); }

extern "C" uint8_t ee_units_host_can_produce(void* inPlayer, int32_t inTechnology)
{
    return static_cast<EEPlayer*>(inPlayer)->CanProduce(inTechnology, 0x20, 1, true, 3, NULL) ? 1 : 0;
}

extern "C" void ee_units_host_unit_add_farm_target(uint32_t inUnit, uint32_t inTarget)
{
    ee_units_cu_body(EE_UNITS_CU_DO_ADD_BUILD_TARGET, ComplexOf(inUnit), (int64_t)(uintptr_t)(UnitOf(inTarget)), 0, 0);
}

extern "C" void ee_units_host_unit_order_build(uint32_t inUnit, uint32_t inTarget)
{
    ee_units_cu_body(EE_UNITS_CU_DO_ORDER_REPAIR, ComplexOf(inUnit), (int64_t)(uintptr_t)(UnitOf(inTarget)), 0, 0);
}

extern "C" void ee_units_host_unit_drop_gathered(uint32_t inUnit)
{
    ee_units_cu_body(EE_UNITS_CU_DO_SET_GATHERED_RESOURCE, (ComplexOf(inUnit)), (int64_t)(uintptr_t)NULL, 0, 0);
}

extern "C" void ee_units_host_work_farm(uint32_t inFarm, uint32_t inUnit)
{
    EEWorkFarm(ComplexOf(inFarm), ComplexOf(inUnit));
}

// a read
extern "C" uint8_t ee_units_host_technology_contains(void* inPlayer, int32_t inTechnology, int64_t inUnitType)
{
    return NodeOf(inPlayer, inTechnology)->Contains((long)inUnitType) ? 1 : 0;
}

// a read
extern "C" int64_t ee_units_host_calamity_cost(void* inClass)
{
    return (int64_t)static_cast<EECalamityClass*>(inClass)->GetCost();
}

extern "C" void ee_units_host_unit_clear_goals(uint32_t inUnit)
{
    ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_GOALS, ComplexOf(inUnit), 0, 0, 0);
}

// ---- EEMSetAirportCommand's and EEMSetRallyGoal's calls (rally.rs) ----

extern "C" void* ee_units_host_player_selection(void* inPlayer)
{
    return static_cast<EEGroup*>(static_cast<EEPlayer*>(inPlayer)->mActiveGroup);
}

// the reads below are made on the objects
extern "C" uint8_t ee_units_host_unit_seen_by(uint32_t inUnit, void* inPlayer)
{
    return EECombatIsSeenBy(UnitOf(inUnit), static_cast<EEPlayer*>(inPlayer), true) ? 1 : 0;
}

extern "C" uint8_t ee_units_host_unit_can_attack_class(uint32_t inUnit, uint32_t inTarget)
{
    return ComplexOf(inUnit)->CanAttackClass(UnitOf(inTarget)->mUnitClass) ? 1 : 0;
}

extern "C" void ee_units_host_unit_clear_goal_queue(uint32_t inUnit, int64_t inQueue)
{
    ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE, ComplexOf(inUnit), (unsigned long)inQueue, 0, 0);
}

extern "C" void ee_units_host_unit_clear_all_goal_queues(uint32_t inUnit)
{
    ee_units_cu_small(EE_UNITS_CU_S_DO_CLEAR_ALL_GOAL_QUEUES, ComplexOf(inUnit), NULL, 0);
}

extern "C" void ee_units_host_unit_queue_goal(uint32_t inUnit, void* inGoal, int64_t inQueue)
{
    ComplexOf(inUnit)->QueueGoal(static_cast<EEUnitGoal*>(inGoal), (long)inQueue);
}

extern "C" void ee_units_host_unit_clear_build_targets(uint32_t inUnit)
{
    ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_BUILD_TARGETS, ComplexOf(inUnit), 0, 0, 0);
}

extern "C" void ee_units_host_unit_action_changed(uint32_t inUnit)
{
    ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, ComplexOf(inUnit)->mUnitClass, ComplexOf(inUnit), 0, 0, 0, 0.0f);
}

extern "C" void ee_units_host_unit_halt(uint32_t inUnit)
{
    ee_units_cu_body(EE_UNITS_CU_DO_HALT, ComplexOf(inUnit), 0, 0, 0);
}

extern "C" void ee_units_host_player_event(void* inPlayer, int64_t inX, int64_t inY, int32_t inCode)
{
    static_cast<EEPlayer*>(inPlayer)->mEvents.AddEvent(U2DPoint<long>((long)inX, (long)inY), 2, static_cast<EEPlayer*>(inPlayer), inCode, false);
}

extern "C" uint8_t ee_units_host_scenario_game()
{
    return gWorld.mGameOptions.mIsScenarioGame ? 1 : 0;
}

extern "C" void ee_units_host_unit_queue_research(uint32_t inUnit, int32_t inTechnology, uint8_t inFront)
{
    ee_units_cu_more(EE_UNITS_CUM_DO_QUEUE_RESEARCH, ComplexOf(inUnit), (long)(inTechnology), inFront != 0, 0, 0.0f, 0.0f, 0.0f, NULL, NULL);
}

extern "C" float ee_units_host_player_class_scale(int64_t inPlayerID, int32_t inUnitType)
{
    return gWorld.mPlayers[inPlayerID]->mUnitClassUpgrades[gUnitClassTable[inUnitType]->mUnitType]->mScale;
}

// ---- the bodies' statements (the units' lane, round 8: ee_units uh_body.rs, the bodies of the calls above that
// were more than one statement; the shared locals below stand for their locals, each set or cleared where it was
// declared)
static GE3DPoint sUhPoint;
static GE3DPoint sUhGround;
static long sUhXY[2];
static long sUhRing;
static U2DPoint<long> sUhTile;
static std::vector<EEComplexUnit*> sUhUnits;
static std::vector<EEComplexUnit*> sUhRejected;
static EECivPower sUhPower;
static GETransformation sUhTransformation;

template <class T> static T* UhObject(uint64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }

static uint32_t UhID(uint64_t inUnit) { return (uint32_t)inUnit; }

static RTSTileUnitNode* UhNode(uint64_t inNode) { return UhObject<RTSTileUnitNode>(inNode); }

static EEUGRust* UhGoal(uint64_t inGoal) { return static_cast<EEUGRust*>(UhObject<EEUnitGoal>(inGoal)); }

extern "C" int64_t ee_units_uh_host(int32_t inOp, uint64_t inA, uint64_t inB, int64_t inC, int64_t inD, float* f)
{
    switch (inOp) {
    case EE_UNITS_UH_MAP_HEIGHT: f[0] = gWorld.GetMap()->GetHeight(GE3DPoint(f[0], f[1], 0.0f)); return 0;
    case EE_UNITS_UH_NEAREST_TOWN: return EEObj(ComplexOf(UhID(inA))->FindNearestTown());
    case EE_UNITS_UH_TOWN_PATROL_GROUP: return EEObj(UhObject<EETown>(inB)->mPatrolGroup);
    case EE_UNITS_UH_ADD_BUILD_TARGET: ee_units_cu_body(EE_UNITS_CU_DO_ADD_BUILD_TARGET, UnitOf(UhID(inA))->mComplexUnit, (int64_t)(uintptr_t)(UnitOf(UhID(inB))), 0, 0); return 0;
    case EE_UNITS_UH_ORDER_REPAIR: ee_units_cu_body(EE_UNITS_CU_DO_ORDER_REPAIR, UnitOf(UhID(inA))->mComplexUnit, (int64_t)(uintptr_t)(UnitOf(UhID(inB))), 0, 0); return 0;
    case EE_UNITS_UH_START_ACTION: ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, UnitOf(UhID(inA))->mComplexUnit, (long)inC, 0, 0); return 0;
    case EE_UNITS_UH_ACTION_CHANGED: ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, UnitOf(UhID(inA))->mComplexUnit->mUnitClass, UnitOf(UhID(inA))->mComplexUnit, 0, 0, 0, 0.0f); return 0;
    case EE_UNITS_UH_C_START_ACTION: ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, ComplexOf(UhID(inA)), (long)inC, 0, 0); return 0;
    case EE_UNITS_UH_C_ACTION_CHANGED: ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, ComplexOf(UhID(inA))->mUnitClass, ComplexOf(UhID(inA)), 0, 0, 0, 0.0f); return 0;
    case EE_UNITS_UH_ADD_PATROL_GROUP: ee_units_lists_add(UhObject<EEPlayer>(inA)->mLists, EE_UNITS_LISTS_PATROLS, (uint64_t)(uintptr_t)(UhObject<EEPPatrolGroup>(inB))); return 0;
    case EE_UNITS_UH_PATROL_GOAL: return EEObj(static_cast<EEUnitGoal*>(EEPatrolGoalCast(ComplexOf(UhID(inA))->GetGoal())));
    case EE_UNITS_UH_GOAL_PATROL_GROUP: return EEObj(UhGoal(inB)->GetPatrolGroup());
    case EE_UNITS_UH_CLOSEST_TILE: return EEObj(gWorld.GetMap()->GetClosestTile(&(sUhPoint = GE3DPoint(f[0], f[1], 0.0f)), &(sUhXY[0] = (long)inC), &(sUhXY[1] = (long)inD)));
    case EE_UNITS_UH_X: return sUhXY[0];
    case EE_UNITS_UH_Y: return sUhXY[1];
    case EE_UNITS_UH_NODE_BLOCKS: return UhNode(inB)->mUnit->mUnitClass->mTileSize > 1 && !UhNode(inB)->mUnit->IsPassableBy(ComplexOf(UhID(inA))->GetComplexUnit());
    case EE_UNITS_UH_NEAREST_FOOTPRINT: ee_units_eu_nearest_footprint_tile(static_cast<EEUnit*>(ComplexOf(UhID(inA))), UhNode(inB)->mUnit, &(sUhXY[0] = (long)inC), &(sUhXY[1] = (long)inD)); return 0;
    case EE_UNITS_UH_NEW_PIECES: return EEObj(new std::vector<EEUnit*>());
    case EE_UNITS_UH_PIECES_SIZE: return (int64_t)UhObject<std::vector<EEUnit*> >(inB)->size();
    case EE_UNITS_UH_PIECE_ID: return (uint32_t)(*UhObject<std::vector<EEUnit*> >(inB))[(size_t)inC]->mUnitID;
    case EE_UNITS_UH_DELETE_PIECES: delete UhObject<std::vector<EEUnit*> >(inB); return 0;
    case EE_UNITS_UH_MAKE_BUILDING: return EEObj(EEMakeBuilding(UhObject<EEPlayer>(inA), (long)(int64_t)inB, (long)inC, (long)inD));
    case EE_UNITS_UH_RESET_RING: sUhRing = 1; return 0;
    case EE_UNITS_UH_FIND_FREE_FARM: return EEObj(EEFindFreeFarm(UhObject<EEComplexUnit>(inB), 1, &sUhRing));
    case EE_UNITS_UH_UNITS_CLEAR: sUhUnits.clear(); return 0;
    case EE_UNITS_UH_UNITS_PUSH: sUhUnits.push_back(ComplexOf(UhID(inA))); return 0;
    case EE_UNITS_UH_UNITS_SIZE: return (int64_t)sUhUnits.size();
    case EE_UNITS_UH_UNITS_ID: return (uint32_t)sUhUnits[(size_t)inC]->mUnitID;
    case EE_UNITS_UH_SORT_FARMS: EESortFarms(sUhUnits, (long)inC, (long)inD, inB != 0); return 0;
    case EE_UNITS_UH_LOAD_GATHER_GOAL: return EEObj(static_cast<EEUnitGoal*>(EEGatherGoalCast(ComplexOf(UhID(inA))->GetLoadGoal())));
    case EE_UNITS_UH_GATHER_RESOURCE: return EEObj(UhGoal(inB)->GetGatherResource());
    case EE_UNITS_UH_CAN_TAKE: return ComplexOf(UhID(inA))->CanTake(ComplexOf(UhID(inB)), ComplexOf(UhID(inB))->mResourceType);
    case EE_UNITS_UH_NODE_CALAMITY_CLASS: return EEObj(EECalamityManager::GetInstance()->GetCalamityClass((EECalamityEnum)UhObject<EETechTreeNode>(inB)->mData->mCalamity));
    case EE_UNITS_UH_CLASS_ENUM: return (int32_t)UhObject<EECalamityClass>(inB)->mClassEnum;
    case EE_UNITS_UH_CAST_BY_ALL: return UhObject<EECalamityClass>(inB)->mIsCastByAllSelected;
    case EE_UNITS_UH_CAN_CAST_AT: return (int64_t)UhObject<EECalamityClass>(inB)->CanCastAt(ComplexOf(UhID(inA)), sUhPoint, (unsigned long)(int32_t)inC, (unsigned long)(int32_t)(inC >> 32), true, (uint32_t)inD != 0xffffffffu ? UnitOf((uint32_t)inD) : NULL);
    case EE_UNITS_UH_RESET_POINT: sUhPoint = GE3DPoint(); return 0;
    case EE_UNITS_UH_SPLIT_CASTERS: ActiveOf(UhObject<void>(inA))->SplitCalamityCasters(UhObject<EECalamityClass>(inB), UhObject<EETechTreeNode>((uint64_t)inC), (uint32_t)inD != 0xffffffffu ? UnitOf((uint32_t)inD) : NULL); return 0;
    case EE_UNITS_UH_TILE_DOPPELGANGERS: return (int64_t)UhObject<EETile>(inB)->GetNumDoppelgangers();
    case EE_UNITS_UH_TILE_DOPPELGANGER_UNIT: return EEObj(UhObject<EETile>(inB)->mDoppelgangers[(size_t)inC]->mUnit);
    case EE_UNITS_UH_ATTACKABLE: return UnitOf(UhID(inA))->mUnitClass->CanBeAttacked() && EEDamageFactor(UnitOf(UhID(inA))->mUnitClass->mFamily, (long)inC) > 0.0f;
    case EE_UNITS_UH_CLEAR_AIR_TRAFFIC: ee_units_atc_clear_airport_queue(ComplexOf(UhID(inA))->GetPlayer()->mAirTraffic[ComplexOf(UhID(inA))->GetUnitClass()->mAirTrafficType - 1], ComplexOf(UhID(inA)), 0); return 0;
    case EE_UNITS_UH_NEW_GARRISON_LOAD: return EEObj(static_cast<EEUnitGoal*>(EEUGRust::NewLoad(kGoalLoadGarrison, ComplexOf(UhID(inA)), sUhUnits, true)));
    case EE_UNITS_UH_LOAD_VALID: return UhGoal(inB)->IsLoadGarrisonValid();
    case EE_UNITS_UH_DELETE_GOAL: delete UhGoal(inB); return 0;
    case EE_UNITS_UH_SET_GOAL: ee_units_unit_set_goal((uint64_t)(uintptr_t)ComplexOf(UhID(inA)), (uint64_t)(uintptr_t)(UhGoal(inB)), 0, (int32_t)0); return 0;
    case EE_UNITS_UH_GOAL_CLONE: return EEObj(static_cast<EEUnitGoal*>(UhGoal(inB)->Clone()));
    case EE_UNITS_UH_LOAD_GOAL: return EEObj(ComplexOf(UhID(inA))->GetLoadGoal());
    case EE_UNITS_UH_ADD_LOAD_UNITS: UhGoal(inB)->AddLoadUnits(sUhUnits); return 0;
    case EE_UNITS_UH_NEW_LOAD: return EEObj(static_cast<EEUnitGoal*>(EEUGRust::NewLoad((unsigned char)inC, ComplexOf(UhID(inA)), sUhUnits, inD != 0)));
    case EE_UNITS_UH_LOAD_UNIT_TILE: sUhTile = UhGoal(inB)->GetLoadUnitTile(); return 0;
    case EE_UNITS_UH_TILE_POINT_X: return sUhTile.GetX();
    case EE_UNITS_UH_TILE_POINT_Y: return sUhTile.GetY();
    case EE_UNITS_UH_REJECTED_CLEAR: sUhRejected.clear(); return 0;
    case EE_UNITS_UH_FILTER: EEUnitClassOfKind<EE_CLASS_KIND_TRANSPORT>(ComplexOf(UhID(inA))->mUnitClass)->FilterLoadable(&sUhUnits, ComplexOf(UhID(inA)), &sUhRejected); return 0;
    case EE_UNITS_UH_REJECTED_SIZE: return (int64_t)sUhRejected.size();
    case EE_UNITS_UH_REJECTED_ID: return (uint32_t)sUhRejected[(size_t)inC]->mUnitID;
    case EE_UNITS_UH_NODE_BUNDESWEHR: return gCivPowersManager.GetPower(kCivPowerBundeswehr, sUhPower = EECivPower()) && sUhPower.mTechnology == UhObject<EETechTreeNode>(inB)->mData->mPrerequisite1;
    case EE_UNITS_UH_NODE_MAKES_UNIT: return UhObject<EETechTreeNode>(inB)->mData->mMakesUnit;
    case EE_UNITS_UH_IS_EPOCH: return EEIsEpochID((long)inC);
    case EE_UNITS_UH_GROUND_POINT: gWorld.GetMap()->GetGroundPoint(GE3DPoint(f[0], f[1], 0.0f), sUhGround = GE3DPoint()); return 0;
    case EE_UNITS_UH_RESET_TRANSFORMATION: sUhTransformation = GETransformation(); return 0;
    case EE_UNITS_UH_FACE_PI: sUhTransformation.SetOrientationYPR(3.1415927f, 0.0f, 0.0f); return 0;
    case EE_UNITS_UH_POSITION_AT_GROUND: sUhTransformation.SetPosition(sUhGround.GetX(), sUhGround.GetY(), sUhGround.GetZ()); return 0;
    case EE_UNITS_UH_CREATE_AT: return EEObj(gUnitClassTable[inC]->CreateUnitAt(sUhTransformation, (long)inD, false, NULL));
    case EE_UNITS_UH_CLEAR_RELOAD: UhObject<EEUnit>(inB)->mComplexUnit->SetReloadTimer(0); return 0;
    case EE_UNITS_UH_FULL_POWER: UhObject<EEUnit>(inB)->mComplexUnit->SetPower(UhObject<EEUnit>(inB)->mComplexUnit->mStats->mPower); return 0;
    case EE_UNITS_UH_UPGRADE_CREATION_SOUND: return EEObj(gWorld.mPlayers[inD]->mUnitClassUpgrades[gUnitClassTable[inC]->mUnitType]->mCreationSound);
    case EE_UNITS_UH_PLAY_SOUND: gSoundManager->Play(UhObject<EESoundObject>(inB)->mSampleID, UhObject<EESoundObject>(inB)->mVolume, 0.0f, 1.0f, false, NULL); return 0;
    case EE_UNITS_UH_CREATE_BUILDING: return EEObj(gUnitClassTable[(long)inA]->CreateUnit((long)inC, (long)inD, (long)(int64_t)inB, false, NULL));
    case EE_UNITS_UH_SET_BUILT: UhObject<EEUnit>(inB)->mComplexUnit->SetBuilt(1, 0, 1); return 0;
    case EE_UNITS_UH_IS_TRANSPORT: return ComplexOf(UhID(inA))->mUnitClass->IsTransport();
    default: return 0;
    }
}

// TEST ONLY: the group command sweep (USGC records; ee_sim units/group_sweep.rs), its towns' hull reads inside a
// geometry capture scope (they are the sweep's, not the game's: the HULL/AREA records skip them)
extern "C" void ee_units_group_command_sweep();

void EEGroupCommandSweep()
{
    EEGeomCaptureScope theScope;
    ee_units_group_command_sweep();
}
