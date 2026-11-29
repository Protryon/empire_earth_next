// C:\EEX\Empire Earth\AI Thread\EEComputerPlayer.cpp (folder inferred; the class keys "EEComputerPlayer-Data" and
// "EEComputerPlayer-CPU Only Flag"; RTTI EEComputerPlayer, vtable 0x43a57c). A computer player: 0x2ce2e..0x412b1
// (EEArtificialIntelligence.cpp ends at 0x2ce2e; EECPAGOrder.cpp starts at 0x412b1).
// Port (the AI Thread cluster, round 7): the class keeps its vtable and its members, each one call into Rust
// (ee_sim::cp player_game.rs: the events, the tick, the start, the load and save's parts, the favourite screener,
// the hero count); this file is that and ee_cp_player_host, the C++ the Rust bodies ask for (EEPlayer's own
// members, the goals, the placement's file part, the tech tree's epochs), one statement each.
#include <windows.h>
#include <vector>
#include <deque>
#include <map>
#include <utility>
#include <algorithm>
#include <math.h>

#include "lle/LowLevelEngine.h"
#include "lle/GETerrainMesh.h"

#include "ee/EEPhysics.h"
#include "ee/EEPlayer.h"
#include "ee/EEComputerPlayer.h"
#include "ee/EECPTrace.h"
#include "ee/EESaveGameFiles.h"
#include "ee/EECPEngine.h"
#include "ee/EEUnit.h"
#include "ee/EEMap.h"
#include "ee/RTSWorld.h"
#include "ee/EEWorld.h"
#include "ee/EEAIContinentManager.h"
#include "ee/EEUGRust.h"
#include "rust/game/gamecpp.h"   // the wonder victory (ee_game gamecpp civilization.rs)
#include "ee/EECPBehavior.h"
#include "ee/EECPNextUnits.h"
#include "ee/EECPNext.h"
#include "ee/EEUnitSetManager.h"
#include "ee/EECombatGoals.h"
#include "rust/data/ffi.h"   // ee_data_rules_ai_level
#include "rust/sim/units.h"
#include "rust/game/tech_tree.h"
#include "rust/sim/tech.h"
#include "lle/U2DPolygon.h"
#include "lle/U2DSparseArray.h"
#include "ee/EEAEManager.h"
#include "ee/EEAreaEffectTemplate.h"
#include "ee/EEAIChokePoint.h"
#include "ee/EEAIContinent.h"
#include "ee/EECivPowersManager.h"
#include "ee/EECPPlacement.h"
#include "ee/EETown.h"
#include "ee/EEUnitClassKinds.h"
#include "rust/game/screens.h"
#include "rust/sim/ai.h"
#include "rust/sim/astar.h"
#include "rust/sim/cp.h"

// The existing civilization-loader helper declared in EEAResetAllPlayerInfo.h (0x2806e7).
long EEApplyCivilizationFile(UString& ioName, EEPlayer* inPlayer);

#define EECP_THIS ((uint64_t)(uintptr_t)static_cast<EEPlayer*>(this))
#define EECP_UNIT(u) ((uint64_t)(uintptr_t)static_cast<const RTSUnit*>(u))

// chain at 0x42ce2e: the class keys (class static members; provisional names)
const UString EEComputerPlayer::sData("EEComputerPlayer-Data");
const UString EEComputerPlayer::sCPUOnlyFlag("EEComputerPlayer-CPU Only Flag");

static_assert(sizeof(EeCpBehavior) == sizeof(EECPBehavior), "ee_sim::cp::init reads gCPBehaviors as EeCpBehavior");

void EEComputerPlayer::DetachUnitFromAI(EEComplexUnit* inUnit) { ee_cp_pl_detach_unit(EECP_UNIT(inUnit)); }

void EEComputerPlayer::UnitCompleted(EEComplexUnit* inUnit) { ee_cp_pl_unit_completed(EECP_THIS, EECP_UNIT(inUnit)); }


void EEComputerPlayer::DamageTaken(long inPlayer, long inAmount, EEUnit* inUnit) { ee_cp_pl_damage_taken(EECP_THIS, inPlayer, inAmount, EECP_UNIT(inUnit)); }

void EEComputerPlayer::FlareReceived(EEPlayer* inFrom, const U2DPoint<long>& inTile)
{
    ee_cp_pl_flare(EECP_THIS, (uint64_t)(uintptr_t)inFrom, inTile.mX, inTile.mY);
}

void EEComputerPlayer::UnitsSwapped(std::vector<EEPUnitSwap>& ioSwaps)
{
    ee_cp_pl_units_swapped(EECP_THIS, reinterpret_cast<const EeCpUnitSwap*>(ioSwaps.data()), ioSwaps.size(), (uint64_t)(uintptr_t)&ioSwaps);
}

// port: set by EEWorld::CreatePlayers while it repairs the players of a loaded game from save version 0.260 on; the
// computer players' managers are then restored after every player's RepairPointers, not after their own (seed 3's
// 1350 s save: player 3's attack sub group lost its task's town, player 2 having been repaired first)
bool gDeferComputerPlayerRestore = false;


// Appends a goal to one of the unit's goal queues and refreshes its goals
void EEComplexUnit::QueueGoal(EEUnitGoal* inGoal, long inItem)
{
    EEUnitGoal* theGoal = inGoal;
    EEUnitVectorItem& theItem = this->mGoalQueues[inItem];
    theItem.mGoals.push_back(theGoal);
    theGoal->SetOwner(theItem.GetUnit());
    this->RefreshGoals();
    ee_units_unit_refresh_active_goal((uint64_t)(uintptr_t)this);
}

void EEComputerPlayer::UnitStranded(EEComplexUnit* inUnit) { ee_cp_pl_unit_stranded(EECP_THIS, EECP_UNIT(inUnit)); }

void EEComputerPlayer::UnitPlaced(EEComplexUnit* inUnit) { ee_cp_pl_unit_placed(EECP_THIS, EECP_UNIT(inUnit)); }

void EEComputerPlayer::UnitTaken(RTSUnit* inUnit, bool inSwapped) { ee_cp_pl_unit_taken(EECP_THIS, EECP_UNIT(inUnit), inSwapped); }

void EEComputerPlayer::UnitGoalDone(EEComplexUnit* inUnit) { ee_cp_pl_unit_goal_done(EECP_THIS, EECP_UNIT(inUnit)); }

bool EEComputerPlayer::AvoidsEnemies(EEComplexUnit* inUnit) { return ee_cp_pl_avoids_enemies(EECP_THIS, EECP_UNIT(inUnit)); }

// the after-load fixups of player_game.rs: inCall(inBox) at the loaded game's first tick
// the lobby's difficulty (ee_ai personality.rs: the cheats it keeps; was EECPTrace.cpp's)
extern "C" uint32_t ee_ai_host_difficulty()
{
    return (uint32_t)gWorld.mLobbyOptions.mDifficulty;
}

extern "C" void ee_cp_after_load(void (*inCall)(uint64_t), uint64_t inBox)
{
    EEAfterLoad([inCall, inBox]() { inCall(inBox); });
}

extern "C" uint64_t ee_cp_computer_at(uint32_t inID)
{
    return inID < gWorld.mNumPlayers && gWorld.mPlayers[inID] != NULL ? (uint64_t)(uintptr_t)static_cast<EEPlayer*>(gWorld.mPlayers[inID]->mComputerPlayer) : 0;
}

// the scratch name of ChooseCivilization (EE_CP_PLAYER_CIV_*)
static UString sCivName;

// The computer player's world (ee_sim::cp events.rs and player_game.rs over EE_CP_PLAYER_*; `inA`, `inB` units, players
// or C++ objects): one statement each
extern "C" int64_t ee_cp_player_host(const EeCpPlaceCtx* inContext, int32_t inOp, uint64_t inA, uint64_t inB,
    EeCpPlaceIo* io)
{
    EEComputerPlayer* thePlayer = static_cast<EEComputerPlayer*>(reinterpret_cast<EEPlayer*>((uintptr_t)inContext->player));
    EEUnit* theUnit = reinterpret_cast<EEUnit*>((uintptr_t)inA);
    EEComplexUnit* theComplex = static_cast<EEComplexUnit*>(theUnit);
    EEUGRust* theGoal = reinterpret_cast<EEUGRust*>((uintptr_t)inB);
    const int64_t* v = io->v;
    switch (inOp) {
    case EE_CP_PLAYER_BEHAVIOR_FLOAT: io->f[0] = gCPBehaviors[(long)v[0]].mFloatValue;
        return 0;
    case EE_CP_PLAYER_BASE_POP_LIMIT: return thePlayer->Dispatch(EE_UNITS_PLAYER_POPULATION_LIMIT, NULL, 0, 0, true);
    case EE_CP_PLAYER_TEAM_WONDERS: return ee_gamecpp_wonder_enough((size_t)v[0]) ? 1 : 0;
    case EE_CP_PLAYER_NUM_PLAYERS: return (int64_t)gWorld.mNumPlayers;
    case EE_CP_PLAYER_HUMAN: return gWorld.mPlayers[(size_t)v[0]] == NULL ? -1 : gWorld.mPlayers[(size_t)v[0]]->IsHuman() ? 1 : 0;
    case EE_CP_PLAYER_POPULATION: return (long)ee_units_player_econ(EEPlayerRefs(gWorld.mPlayers[(size_t)v[0]]), EE_UNITS_ECON_TOTAL_POPULATION, NULL, true, true, 0, 0, 0, 0.0f, NULL);
    case EE_CP_PLAYER_HANDLE: return (int64_t)(uintptr_t)gWorld.GetPlayer((unsigned long)v[0]);
    case EE_CP_PLAYER_UNIT_CONTINENT_AT: return (int64_t)(uintptr_t)gContinentManager.GetContinentAt(theUnit);
    case EE_CP_PLAYER_IS_EPOCH: return EEIsEpochID((long)v[0]) ? 1 : 0;
    case EE_CP_PLAYER_UNIT_IS_BUILDING: return theComplex->mUnitClass->IsBuilding() ? 1 : 0;
    case EE_CP_PLAYER_UNIT_OBSOLETE: return theComplex->GetTechTreeNode() != NULL && ee_gamecpp_tech_obj_obsolete(theComplex->GetTechTreeNode()) ? 1 : 0;
    case EE_CP_PLAYER_SEEN_BY: return EECombatIsSeenBy(theComplex, reinterpret_cast<EEPlayer*>((uintptr_t)inB), true) ? 1 : 0;
    case EE_CP_PLAYER_KILL: theComplex->Kill(true, false, false);
        return 0;
    case EE_CP_PLAYER_IS_TRANSPORT: return theUnit->mUnitClass->IsTransport() ? 1 : 0;
    case EE_CP_PLAYER_BASE_ADD_RESOURCE: thePlayer->EEPlayer::AddResource((long)v[0], (long)v[1]);
        return 0;
    case EE_CP_PLAYER_NEXT_STATE_GET: return (int64_t)(uintptr_t)EECPNextGetState(thePlayer);
    case EE_CP_PLAYER_BASE_CAN_PRODUCE:
        return thePlayer->EEPlayer::CanProduce((long)v[0], (long)v[1], (long)v[2], v[3] != 0, (long)v[4], reinterpret_cast<UWideString*>((uintptr_t)inA)) ? 1 : 0;
    case EE_CP_PLAYER_BASE_UNIT_COMPLETED: thePlayer->EEPlayer::UnitCompleted(theComplex);
        return 0;
    case EE_CP_PLAYER_BASE_UNIT_PLACED: thePlayer->EEPlayer::UnitPlaced(theComplex);
        return 0;
    case EE_CP_PLAYER_BASE_UNIT_TAKEN: thePlayer->EEPlayer::UnitTaken(static_cast<RTSUnit*>(theUnit), v[0] != 0);
        return 0;
    case EE_CP_PLAYER_BASE_DAMAGE_TAKEN: thePlayer->EEPlayer::DamageTaken((long)v[0], (long)v[1], theUnit);
        return 0;
    case EE_CP_PLAYER_IS_ALLY: return thePlayer->IsAlly(reinterpret_cast<EEPlayer*>((uintptr_t)inA)) ? 1 : 0;
    case EE_CP_PLAYER_EPOCH_MEDIA: static_cast<EETechTreeEpoch*>(thePlayer->mTechnologies->Get((long)v[0]))->EpochWalk(EeTechEpochOp::MediaOfKind, 7, v[1] != 0, (EEComplexUnit*)ee_gamecpp_tech_tree_player(thePlayer->mTechnologies->Get((long)v[0])->mTree));
        return 0;
    case EE_CP_PLAYER_BASE_EPOCH_MEDIA_LOADED: thePlayer->EEPlayer::EpochMediaLoaded((long)v[0]);
        return 0;
    case EE_CP_PLAYER_BASE_EPOCH_MEDIA_UNLOADED: thePlayer->EEPlayer::EpochMediaUnloaded((long)v[0]);
        return 0;
    case EE_CP_PLAYER_EPOCH_RESEARCH: if (EETechTreeNode* theNode = thePlayer->mTechnologies->Get((long)v[0])) if (theNode->mLists != 0) static_cast<EETechTreeEpoch*>(theNode)->ResearchKind(7, true);
        return 0;
    case EE_CP_PLAYER_CIV_SET_NAME: sCivName = UString((const char*)(uintptr_t)inA);
        return 0;
    case EE_CP_PLAYER_CIV_APPLY: return EEApplyCivilizationFile(sCivName, thePlayer);
    case EE_CP_PLAYER_CIV_STORE: thePlayer->mCivilizationFile = sCivName;
        return 0;
    case EE_CP_PLAYER_SPACE_MAP: return gWorld.mMap->mTerrainMesh.GetIsSpaceMap() ? 1 : 0;
    case EE_CP_PLAYER_BASE_UNITS_SWAPPED: thePlayer->EEPlayer::UnitsSwapped(*reinterpret_cast<std::vector<EEPUnitSwap>*>((uintptr_t)inA));
        return 0;
    case EE_CP_PLAYER_BASE_CLEAR: thePlayer->EEPlayer::Clear();
        return 0;
    case EE_CP_PLAYER_BASE_REPAIR: return thePlayer->EEPlayer::RepairPointers((unsigned long)v[0], (unsigned long)v[1]);
    case EE_CP_PLAYER_DEFER_RESTORE: return gDeferComputerPlayerRestore ? 1 : 0;
    case EE_CP_PLAYER_CAN_MOVE_ON: return theUnit->GetUnitClass()->CanMoveOnTerrain(theComplex, (long)v[0]) ? 1 : 0;
    case EE_CP_PLAYER_ADD_STRANDED: ee_units_lists_add(static_cast<EEPlayer*>(thePlayer)->mLists, EE_UNITS_LISTS_STRANDED, (int64_t)(uintptr_t)(void*)theUnit);
        return 0;
    case EE_CP_PLAYER_QUEUE_LOCATION: theComplex->QueueGoal(EEUGRust::NewLocation(io->f[0], io->f[1], io->f[2], false, true, false, 0.0f, false, false), 0);
        return 0;
    case EE_CP_PLAYER_DETACH: thePlayer->DetachUnitFromAI(theComplex);
        return 0;
    case EE_CP_PLAYER_RESET_SOL: thePlayer->mTechnologies->Get(thePlayer->mTechnologies->mCurrentEpoch)->mCurrentSOL = 0;
        return 0;
    case EE_CP_PLAYER_BASE_EPOCH_REACHED: thePlayer->EEPlayer::EpochReached((long)v[0]);
        return 0;
    case EE_CP_PLAYER_EPOCH_SPAN: return gWorld.mGameOptions.mEpochEnd - gWorld.mGameOptions.mEpochStart + 1;
    case EE_CP_PLAYER_RANDOM_RANGE: return gPhysics->GetRandom((long)v[0], (long)v[1]);
    case EE_CP_PLAYER_BASE_LOAD: return thePlayer->EEPlayer::Load((unsigned long)v[0], (unsigned long)v[1], *reinterpret_cast<FSFile*>((uintptr_t)inA));
    case EE_CP_PLAYER_BASE_SAVE: return thePlayer->EEPlayer::Save((unsigned long)v[0], (unsigned long)v[1], *reinterpret_cast<FSFile*>((uintptr_t)inA));
    case EE_CP_PLAYER_FILE_OPEN: return reinterpret_cast<FSFile*>((uintptr_t)inA)->GetIsOpen() ? 1 : 0;
    case EE_CP_PLAYER_SAVE_PRIMITIVE: return (int64_t)(uintptr_t)&EESaveFilePrimitive;
    case EE_CP_PLAYER_EPOCH_COUNT: return (long)ee_tech_epoch_count();
    case EE_CP_PLAYER_BASE_TAKE_RESOURCE: thePlayer->EEPlayer::TakeResource((long)v[0], (long)v[1]);
        return 0;
    case EE_CP_PLAYER_BASE_PAY: thePlayer->EEPlayer::Pay(reinterpret_cast<EETechnology*>((uintptr_t)inA), (long)v[0], io->f[0]);
        return 0;
    case EE_CP_PLAYER_BASE_PAY_IMPROVEMENT: thePlayer->EEPlayer::PayImprovement(reinterpret_cast<EEUnitClass*>((uintptr_t)inA), (long)v[0]);
        return 0;
    case EE_CP_PLAYER_CLASS_IS_BUILDING: return reinterpret_cast<EEUnitClass*>((uintptr_t)inA)->IsBuilding() ? 1 : 0;
    case EE_CP_PLAYER_CLASS_IS_TRANSPORT: return reinterpret_cast<EEUnitClass*>((uintptr_t)inA)->IsTransport() ? 1 : 0;
    case EE_CP_PLAYER_CLASS_IS_DROP_SITE: return reinterpret_cast<EEUnitClass*>((uintptr_t)inA)->IsDropSite() ? 1 : 0;
    case EE_CP_PLAYER_CLASS_IS_PRIEST: return reinterpret_cast<EEUnitClass*>((uintptr_t)inA)->IsPriest() ? 1 : 0;
    case EE_CP_PLAYER_CLASS_FLIES_OVER: return reinterpret_cast<EEUnitClass*>((uintptr_t)inA)->FliesOver() ? 1 : 0;
    case EE_CP_PLAYER_BASE_POP_LIMIT_OF: return thePlayer->Dispatch(EE_UNITS_PLAYER_POPULATION_LIMIT, NULL, (long)v[0], 0, true);
    case EE_CP_PLAYER_BASE_CAN_AFFORD: return thePlayer->Dispatch(EE_UNITS_PLAYER_CAN_AFFORD, reinterpret_cast<EETechTreeNode*>((uintptr_t)inA), (long)v[0], (long)v[1], true) != 0 ? 1 : 0;
    case EE_CP_PLAYER_GAME_RESOURCES: return gWorld.mGameOptions.mResources;
    case EE_CP_PLAYER_SCENARIO_GAME: return gWorld.mGameOptions.mIsScenarioGame ? 1 : 0;
    case EE_CP_PLAYER_LOAD_TYPE: return gWorld.mLobbyOptions.mLoadType;
    case EE_CP_PLAYER_EXPLORE_UNSEEN: gWorld.mMap->ExploreUnseen(thePlayer);
        return 0;
    case EE_CP_PLAYER_ENGINE_NAME: EECPNextAppend((void*)(uintptr_t)inA, EECPEngineName(thePlayer));
        return 0;
    case EE_CP_PLAYER_ENGINE_SEES_ALL: return EECPEngineSeesAll(thePlayer) ? 1 : 0;
    case EE_CP_PLAYER_ENGINE_FILLS_GARRISON: return EECPEngineFillsGarrison(thePlayer) ? 1 : 0;
    case EE_CP_PLAYER_BEHAVIORS:
        return (int64_t)(uintptr_t)gCPBehaviors;
    case EE_CP_PLAYER_AI_LEVEL:
        return ee_data_rules_ai_level(EEGetRules().RustRules(), gWorld.mLobbyOptions.mDifficulty);   // ee_data ffi.rs
    case EE_CP_PLAYER_NEXT_DELETE: EECPNextDeleteState(thePlayer);
        return 0;
    case EE_CP_PLAYER_UNITS_DELETE: EECPUnitsDelete(thePlayer);
        return 0;
    case EE_CP_PLAYER_GOAL_COUNT: return (int64_t)theComplex->mGoalQueues[0].mGoals.size();
    case EE_CP_PLAYER_GOAL_STATE_KIND: return theComplex->GetGoalState() != NULL ? (int64_t)theComplex->GetGoalState()->GetKind() : -1;
    case EE_CP_PLAYER_REPAIRABLE: return theComplex->IsRepairable() ? 1 : 0;
    case EE_CP_PLAYER_CLEAR_GOALS: ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE, theComplex, 0, 0, 0);
        return 0;
    case EE_CP_PLAYER_START_ACTION: ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, theComplex, (long)v[0], 0, 0);
        return 0;
    case EE_CP_PLAYER_ACTION_CHANGED: ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, theComplex->mUnitClass, theComplex, 0, 0, 0, 0.0f);
        return 0;
    case EE_CP_PLAYER_GROUP_REMOVE: ee_units_group_do(theComplex->GetActiveGroup(), 1, theComplex);
        return 0;
    case EE_CP_PLAYER_LOAD_UNITS: return (int64_t)theGoal->GetNumLoadUnits();
    case EE_CP_PLAYER_HAS_LOAD_UNIT: return theGoal->HasLoadUnit(theComplex) ? 1 : 0;
    case EE_CP_PLAYER_GOAL_CONDITION: return theGoal->EvaluateCondition(theComplex, (unsigned long)v[0]) ? 1 : 0;
    case EE_CP_PLAYER_LOAD_TILE_X: return theGoal->GetLoadContainerTile().GetX();
    case EE_CP_PLAYER_LOAD_TILE_Y: return theGoal->GetLoadContainerTile().GetY();
    case EE_CP_PLAYER_UNLOAD_AT: ee_units_cu_body(EE_UNITS_CU_DO_UNLOAD_CARGO_AT_TILE, theComplex, (long)v[0], (long)v[1], true);
        return 0;
    case EE_CP_PLAYER_NEW_UNLOAD: return (int64_t)(uintptr_t)EEUGRust::NewUnloadTransport(theComplex, (long)v[0], (long)v[1], true);
    case EE_CP_PLAYER_CAN_UNLOAD: return theGoal->CanUnloadAtDestination() ? 1 : 0;
    case EE_CP_PLAYER_QUEUE_GOAL: theComplex->QueueGoal(theGoal, 0);
        return 0;
    case EE_CP_PLAYER_SET_EMPTY: return gUnitSetManager.GetSet((long)v[0])->IsEmpty() ? 1 : 0;
    case EE_CP_PLAYER_SET_HAS: return gUnitSetManager.GetSet((long)v[0])->Contains((long)v[1]) ? 1 : 0;
    case EE_CP_PLAYER_NODE_OBSOLETE: return ee_gamecpp_tech_obj_obsolete(thePlayer->GetTechTree()->Get((long)v[0])) ? 1 : 0;
    case EE_CP_PLAYER_TOTAL_POPULATION: return (long)ee_units_player_econ(EEPlayerRefs(thePlayer), EE_UNITS_ECON_TOTAL_POPULATION, NULL, v[0] != 0, v[1] != 0, 0, 0, 0, 0.0f, NULL);
    }
    return 0;
}

// ---------------------------------------------------------------------------------------------------------------
// The build manager's world (EECPPlacement.cpp 0x66af0..0x6e8d4 was its unit: the class is Rust's, ee_sim::cp
// placement; its host moved here in player/tech round 7) and the resource centres' (EECPResourceCenter.cpp
// 0x8bbbf..0x8e702: Rust's whole, ee_sim::cp lists.rs and resource_center.rs; its host moved here too)

// ---------------------------------------------------------------------------------------------------------------
// The Rust bodies' context and world

static uint64_t EECPHandle(const void* inObject)
{
    return (uint64_t)(uintptr_t)inObject;
}

template <class T> static T* EECPObject(uint64_t inHandle)
{
    return reinterpret_cast<T*>((uintptr_t)inHandle);
}

// The placement's world (ee_sim::cp::place_game's EE_CP_PLACE_* operations): the original's calls, one each
extern "C" int64_t ee_cp_place_host(const EeCpPlaceCtx* inContext, int32_t inOp, uint64_t inA, uint64_t inB,
    EeCpPlaceIo* io)
{
    EEComputerPlayer* thePlayer = static_cast<EEComputerPlayer*>(EECPObject<EEPlayer>(inContext->player));
    const int64_t* v = io->v;
    switch (inOp) {
    case EE_CP_PLACE_PASSABILITY:
        return (long)ee_units_player_body(static_cast<EEPlayer*>(thePlayer), EE_UNITS_PLAYER_DO_CITIZEN_PASSABILITY, 0, 0, 0, 0.0f);
    case EE_CP_PLACE_HAS_PATHFINDING:
        return gCivPowersManager.HasPower(thePlayer, kCivPowerPathfinding) ? 1 : 0;
    case EE_CP_PLACE_HAS_PLAYER0:
        return gWorld.mPlayers[0] != NULL ? 1 : 0;
    case EE_CP_PLACE_WORLD_UNIT:
        return (int64_t)EECPHandle(gWorld.GetUnit((unsigned long)v[0]));
    case EE_CP_PLACE_CLASS_COUNT:
        return (int64_t)EEUnitClassCount();
    case EE_CP_PLACE_CLASS_EXISTS:
        return gUnitClassTable[(long)v[0]] != NULL ? 1 : 0;
    case EE_CP_PLACE_CLASS_TILE_SIZE:
        return gUnitClassTable[(long)v[0]]->GetTileSize();
    case EE_CP_PLACE_CLASS_TERRAIN:
        return gUnitClassTable[(long)v[0]]->mTerrainTypes[(long)v[1]] ? 1 : 0;
    case EE_CP_PLACE_CLASS_TECHNOLOGY:
        return gUnitClassTable[(long)v[0]]->GetTechnology();
    case EE_CP_PLACE_HAS_MAP:
        return gWorld.mMap != NULL ? 1 : 0;
    case EE_CP_PLACE_IS_EDGE:
        return gWorld.mMap->IsEdgeTile((long)v[0], (long)v[1]) ? 1 : 0;
    case EE_CP_PLACE_LARGEST_CONTINENT:
        return gContinentManager.GetLargestContinent((long)v[0]);
    case EE_CP_PLACE_CONTINENT_FROM_ID:
        return (int64_t)EECPHandle(gContinentManager.GetContinentFromID((unsigned short)v[0]));
    case EE_CP_PLACE_CONTINENT_BY_ID:
        return (int64_t)EECPHandle(gContinentManager.GetContinentByID((unsigned short)v[0]));
    case EE_CP_PLACE_CONTINENT_AT:
        return (int64_t)EECPHandle(gContinentManager.GetContinentAt((long)v[0], (long)v[1]));
    case EE_CP_PLACE_CONTINENT_ID:
        return EECPObject<EEAIContinent>(inA)->GetID();
    case EE_CP_PLACE_CONTINENT_FLAG:
        return gContinentManager.AreAdjacent((long)v[0], (long)v[1]) ? 1 : 0;
    case EE_CP_PLACE_ARE_CONNECTED:
        return ee_astar_cmq_are_connected((uint64_t)(uintptr_t)(EECPObject<EEAIContinent>(inA)), (uint64_t)(uintptr_t)(EECPObject<EEAIContinent>(inB)), (long)v[0]) ? 1 : 0;
    case EE_CP_PLACE_TILE_CONTINENT:
        return gContinentManager.GetContinent(EETileCoordinate((long)v[0], (long)v[1]), kAIPathLandMass);
    case EE_CP_PLACE_UNIT_CONTINENT:
        return gContinentManager.GetContinent(EECPObject<EEUnit>(inA), kAIPathLandMass);
    case EE_CP_PLACE_CONTINENT_ID_AT:
        return gContinentManager.GetContinentID((long)v[0], (long)v[1]);
    case EE_CP_PLACE_CHOKE_AT:
        return gContinentManager.GetChokePointAt(EETileCoordinate((long)v[0], (long)v[1])) != NULL ? 1 : 0;
    case EE_CP_PLACE_HILL_AT:
        return gContinentManager.GetHillAt(EETileCoordinate((long)v[0], (long)v[1])) != NULL ? 1 : 0;
    case EE_CP_PLACE_PATH_AREA_AT:
        return (int64_t)EECPHandle(gContinentManager.GetPathAreaAt(EETileCoordinate((long)v[0], (long)v[1])));
    case EE_CP_PLACE_UNIT_PATH_AREA:
        return (int64_t)EECPHandle(gContinentManager.GetPathAreaAt(EECPObject<EEUnit>(inA)));
    case EE_CP_PLACE_FACING_QUARTER:
        return (long)ee_units_ucn_facing(2, (int32_t)((long)v[0]), (int32_t)((long)v[1]));
    case EE_CP_PLACE_SITE_THREAT:
        return ee_ai_next_site_threat(thePlayer, (long)v[0], (long)v[1], false, NULL) != 0 ? 1 : 0;
    case EE_CP_PLACE_RANDOM:
        return gPhysics->GetRandom(0L, (long)v[0]);
    case EE_CP_PLACE_SPACE_DOCK_OPEN:
        return ee_units_ck_body(EE_UNITS_CK_DO_SPACE_DOCK_SITE_OPEN, (uint64_t)(uintptr_t)thePlayer, 0, (long)v[0], (long)v[1]) != 0 ? 1 : 0;   // uu_cloak.rs
    }
    return 0;
}

// The resource centres' world

static uint64_t EECPRCHandle(const void* inObject)
{
    return (uint64_t)(uintptr_t)inObject;
}

template <class T> static T* EECPRCObject(uint64_t inHandle)
{
    return reinterpret_cast<T*>((uintptr_t)inHandle);
}

// The centres' world (ee_sim::cp::place_game's EE_CP_CENTER_* operations; `inA`, `inB` units): the references, the
// area effects
extern "C" int64_t ee_cp_center_host(const EeCpPlaceCtx* inContext, int32_t inOp, uint64_t inA, uint64_t inB,
    EeCpPlaceIo* io)
{
    EEComputerPlayer* thePlayer = static_cast<EEComputerPlayer*>(EECPRCObject<EEPlayer>(inContext->player));
    EEAreaEffect* theEffect = EECPRCObject<EEAreaEffect>(inB);
    const int64_t* v = io->v;
    switch (inOp) {
    case EE_CP_CENTER_UNIT_REFERENCE: EECPRCObject<EEUnit>(inA)->Reference();
        return 0;
    case EE_CP_CENTER_UNIT_DEREFERENCE: EECPRCObject<EEUnit>(inA)->Dereference();
        return 0;
    case EE_CP_CENTER_WORLD_COMPLEX:
        return (int64_t)EECPRCHandle(static_cast<EEUnit*>(dynamic_cast<EEComplexUnit*>(gWorld.GetUnit((uint32_t)v[0]))));
    case EE_CP_CENTER_HAS_AREA_EFFECT:
        return gAEManager.HasAreaEffect((long)v[0], (long)v[1], (long)v[2], (long)v[3]) ? 1 : 0;
    case EE_CP_CENTER_TEMPLATE_RADIUS: io->f[0] = gAEManager.mTemplates.mItems[(unsigned long)v[0]]->mRadius;
        return 0;
    case EE_CP_CENTER_EFFECT_COUNT:
        return (int64_t)static_cast<EEComplexUnit*>(EECPRCObject<EEUnit>(inA))->mAreaEffects.mCount;
    case EE_CP_CENTER_EFFECT_AT:
        return (int64_t)EECPRCHandle(static_cast<EEComplexUnit*>(EECPRCObject<EEUnit>(inA))->mAreaEffects.mItems[(size_t)v[0]]);
    case EE_CP_CENTER_EFFECT_RADIUS: io->f[0] = ee_screens_ae_radius((uintptr_t)theEffect);
        return 0;
    case EE_CP_CENTER_EFFECT_DIRTY: ee_area_effect_mark_dirty(theEffect);
        return 0;
    case EE_CP_CENTER_EFFECT_RECOUNT: ee_screens_ae_recount((uintptr_t)theEffect, (float)0);
        return 0;
    case EE_CP_CENTER_EFFECT_LEVEL:
        return (long)ee_screens_ae_level((uintptr_t)theEffect);
    case EE_CP_CENTER_UPGRADE:
        return (int64_t)EECPRCHandle(thePlayer->mUnitClassUpgrades[(long)v[0]]);
    }
    return 0;
}
