// C:\EEX\Empire Earth\Scenario Manager\EESMEffect.cpp (file name inferred: no __FILE__): the scenario trigger
// effects, 0x1bb5a5..0x1c1ca9 plus the inline and template COMDATs after them. Unit flags: the exe module set.
#include <windows.h>
#include "lle/LowLevelEngine.h"
#include <vector>
#include "ee/EEScenarioManager.h"
#include <algorithm>
#include <mbstring.h>
#include <stdlib.h>
#include "ee/EESMEffect.h"
#include "ee/EESMObject.h"
#include "ee/EESMArea.h"
#include "lle/USingleton.h"
#include "ee/EECalamityManager.h"   // (also defines DeleteVectorContents: ee/EEDeleteVectorContents.h)
#include "ee/EmpireEarth.h"
#include "ee/RTSWorld.h"
#include "ee/EEWorld.h"
#include "ee/EEPlayer.h"
#include "ee/EEComputerPlayer.h"
#include "ee/EEUnitClassKinds.h"
#include "ee/EEUGRust.h"
#include "ee/EEPhysics.h"
#include "lle/SESoundManager.h"
#include "ee/EEUserInterface.h"
#include "lle/UIForm.h"
#include "lle/UIManager.h"
#include "ee/EEUIManager.h"
#include "ee/EEUIFMainGame.h"
#include "ee/EEGameSound.h"
#include "ee/EEScenarioHost.h"

#include "lle/U2DSparseArray.h"
#include "ee/EEAIArea.h"
#include "ee/EETown.h"

// Reset's and Copy's single statements (effect_copy.rs EE_SCENARIO_EC_*): the texts by number, the record, the objects
extern UWideString EESMEffect::* const kSMETexts[EE_SCENARIO_EC_TEXTS];   // (EEScenarioHost.cpp reads it)
UWideString EESMEffect::* const kSMETexts[EE_SCENARIO_EC_TEXTS] = {&EESMEffect::mName, &EESMEffect::mText, &EESMEffect::mMessage, &EESMEffect::mS64, &EESMEffect::mS78, &EESMEffect::mNewName, &EESMEffect::mFileName, &EESMEffect::mDescription};
EESMEffect* SMEEffectOf(void* inEffect) { return static_cast<EESMEffect*>(inEffect); }
const EESMEffect* SMEEffectOf(const void* inEffect) { return static_cast<const EESMEffect*>(inEffect); }
extern "C" int64_t ee_scenariocpp_effect(uint32_t inOp, void* a, const void* b, int64_t k)
{
    switch (inOp) {
    case EE_SCENARIO_EC_TEXT_CLEAR: SMEEffectOf(a)->*kSMETexts[k] = "";
        return 0;
    case EE_SCENARIO_EC_TEXT_COPY: SMEEffectOf(a)->*kSMETexts[k] = SMEEffectOf(b)->*kSMETexts[k];
        return 0;
    case EE_SCENARIO_EC_FIELDS: return (int64_t)(intptr_t)static_cast<EeScenarioEffectFields*>(SMEEffectOf(a));
    case EE_SCENARIO_EC_OBJECTS_CLEAR: SMEEffectOf(a)->mObjects.clear();
        return 0;
    case EE_SCENARIO_EC_OBJECTS_COPY: SMEEffectOf(a)->mObjects = SMEEffectOf(b)->mObjects;
        return 0;
    }
    return 0;
}

#include "lle/GETerrainMesh.h"
#include "ee/EEMap.h"
#include "ee/EEUnitUtilities.h"
#include "ee/EEMedia.h"
#include "ee/EESoundObject.h"

#include "ee/EEGraphicEffect.h"
#include "ee/EEEnvironmentManager.h"
#include "ee/EEMiniMap.h"
#include "lle/UIFormManager.h"
#include "ee/EEUISCIFormManager.h"
#include "ee/EECalamityClass.h"

extern char gEmptyString[];                 // 0x4e5b98 (pooled "")



#include "ee/EEUnitBehavior.h"

#include "ee/EEHerd.h"
#include "rust/base/math.h"
#include "rust/game/gamecpp.h"
#include "rust/game/screens.h"
#include "rust/game/tech_tree.h"
#include "rust/sim/scenario.h"
#include "rust/sim/units.h"
#include "rust/sim/tech.h"
#include "rust/game/rts.h"


// what one effect's run keeps between its world calls (entry.rs makes and frees it: EE_SCENARIO_WORLD_RUN_*) (ee_scenario effect.rs, effect_ai.rs, task.rs): the
// calamity point and class, the units a calamity found in an area, the graphic effect, the expanded message, the
// camera move's points, the AI's location, task, strategy, requirement and unit ids, the task effects' group, goal,
// load and rejected lists, calamity technologies, and the placement's location, transformation, roll and pitch
// (each as the original's local, so what one player's or unit's pass leaves the next starts from)
// (the points and transformations: the Rust record EeScenarioRunState, its second base, ee_scenario run_state.rs)
struct EESMEffectRun : EESMHostContext, EeScenarioRunState {
    explicit EESMEffectRun(EESMEffect* inEffect) : EESMHostContext(), EeScenarioRunState(ee_scenario_run_state_new()),
        mCalamity(NULL), mGraphic(NULL), mGroup(NULL), mGoal(NULL) { this->mEffect = inEffect; }
    EECalamityClass* mCalamity;
    std::vector<EEUnit*> mSeen;
    EEGraphicEffect* mGraphic;
    UWideString mText;
    EEActiveGroup* mGroup;
    EEUGRust* mGoal;
    std::vector<EEComplexUnit*> mLoad;
    std::vector<EEComplexUnit*> mRejected;
    std::vector<long> mNodeIDs;
    std::vector<long> mCalamities;
    // the single statements' objects (world_compose.rs): the group's searches, the group's and a unit's new goal,
    // the unit a kill holds, the facing's transformation and point, a gate's part, the town patrol's town, group and
    // target, the calamity's tile walk, the weather's tiles
    EEComplexUnit* mFound[2] = {NULL, NULL};
    EEUGRust* mGroupGoal = NULL;
    EEUGRust* mUnitGoal = NULL;
    EEUnit* mHeld = NULL;
    EEComplexUnit* mPart = NULL;
    EETown* mTown = NULL;
    EEPPatrolGroup* mPatrol = NULL;
    EEComplexUnit* mPatrolTarget = NULL;
    EEMapTile* mMapTile = NULL;
    RTSTileUnitNode* mNode = NULL;
    std::vector<U2DPoint<long> > mTiles;
    // Create Units' (on its own run, ee_scenario entry.rs): the units it made, its placement (one for the loop, as the
    // original's: a placement may answer true without writing it), its wall pieces and its transformation
    std::vector<unsigned long> mCreatedUnits;
    std::vector<EEUnit*> mWallPieces;
};
static_assert(offsetof(EESMEffectRun, mPoint) == sizeof(EESMHostContext), "run_state.rs: the values after the host context");

namespace {

EEUnit* SMEUnit(int64_t inID) { return gWorld.GetUnit((unsigned long)inID); }
EEUnit* SMEUnitOrNull(int64_t inID) { return inID < 0 ? NULL : gWorld.GetUnit((unsigned long)inID); }
EEComplexUnit* SMEComplex(int64_t inID) { return gWorld.GetUnit((unsigned long)inID)->mComplexUnit; }
EEPlayer* SMEPlayer(int64_t inIndex) { return gWorld.GetPlayer((unsigned long)inIndex); }
EEComputerPlayer* SMEComputer(int64_t inIndex) { return dynamic_cast<EEComputerPlayer*>(SMEPlayer(inIndex)); }
int64_t SMEPackTile(const U2DPoint<long>& inTile) { return ee_scenario_pack_xy(inTile.GetX(), inTile.GetY()); }
int64_t SMEID(EEUnit* inUnit) { return inUnit != NULL ? (int64_t)(uint32_t)inUnit->mUnitID : -1; }
int64_t SMEPtr(const void* inObject) { return (int64_t)(intptr_t)inObject; }
// a run's value as its GE class (the class derives from the Rust record's field type)
template<class T, class R> T& SMEGe(R& inValue) { return static_cast<T&>(inValue); }

// the campaign's sound folder ("" outside a campaign)
UString SMESoundPath()
{
    UString thePath;
    if (gWorld.mGameOptions.mCampaignName.GetLength() > 0 && gWorld.mGameOptions.mCampaignChecksum > 0)
        thePath = gU52A280;
    else
        thePath = gEmptyString;
    return thePath;
}


}   // namespace

// a class attribute's and Set AI Variable's world calls (ca_compose.rs, ai_store.rs EE_SCENARIO_WK_*: the Rust
// composes EE_SCENARIO_WORLD_CA_* and _AI_STORE and reads and writes the upgrade's, class's and computer player's
// records itself): one statement each, on handles
std::vector<EEHerd*> sSMEHerds;   // GetHerdsOfType's list (the original's local)
EEPlayer* SMEPlayerOf(int64_t inHandle) { return (EEPlayer*)(intptr_t)inHandle; }
EEUnitClassUpgrade* SMEUpgradeOf(int64_t inHandle) { return (EEUnitClassUpgrade*)(intptr_t)inHandle; }
EEUnitClass* SMEClassOf(int64_t inHandle) { return (EEUnitClass*)(intptr_t)inHandle; }
EEUnit* SMEUnitOf(int64_t inHandle) { return (EEUnit*)(intptr_t)inHandle; }
extern "C" int64_t ee_scenariocpp_world_class(void*, uint32_t inOp, const int64_t* a)
{
    switch (inOp) {
    case EE_SCENARIO_WK_CAPTURE:   // TEST ONLY: SMCU (ee/EEScenarioCapture.h)
        ee_scenario_en_cap_unit_change(1, (const long*)(intptr_t)a[0], NULL, SMEPlayerOf(a[1]), SMEUpgradeOf(a[2]), (unsigned int)a[3]);
        return 0;
    case EE_SCENARIO_WK_EFFECT_NEW: return SMEPtr(new EESMEffect);
    case EE_SCENARIO_WK_EFFECT_ADD:
        ee_scenario_en_round(gWorld.mScenarioManager, EE_SCENARIO_MN_ADD_PENDING, &(*(EESMEffect*)(intptr_t)a[0]), 0, 0);
        return 0;
    case EE_SCENARIO_WK_EFFECT_FREE:
        delete (EESMEffect*)(intptr_t)a[0];
        return 0;
    case EE_SCENARIO_WK_SET_RANGE:
        SMEUpgradeOf(a[0])->SetRange(EESMFloat(a[1]));
        return 0;
    case EE_SCENARIO_WK_SET_VELOCITY:
        SMEUpgradeOf(a[0])->SetMaxVelocity(EESMFloat(a[1]));
        return 0;
    case EE_SCENARIO_WK_SIGHT_OFF:
        SMEUnitOf(a[0])->mComplexUnit->SightOffHere();
        return 0;
    case EE_SCENARIO_WK_SIGHT_ON:
        SMEUnitOf(a[0])->SightOnHere();
        return 0;
    case EE_SCENARIO_WK_HERDS_CLEAR:
        sSMEHerds.clear();
        return 0;
    case EE_SCENARIO_WK_HERDS:
        ee_units_player_rest(SMEPlayerOf(a[0]), EE_UNITS_PLAYER_REST_HERDS_OF_TYPE, (uint64_t)(uintptr_t)&sSMEHerds, (long)a[1], 0);
        return 0;
    case EE_SCENARIO_WK_HERD_COUNT: return (int64_t)sSMEHerds.size();
    case EE_SCENARIO_WK_HERD_AT: return SMEPtr(sSMEHerds[(size_t)a[0]]);
    case EE_SCENARIO_WK_HERD_ACTIVE: return ((EEHerd*)(intptr_t)a[0])->mIsActive = a[1] != 0;
    case EE_SCENARIO_WK_AI_FIELDS: return SMEPtr(static_cast<EeCpFields*>(static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))));
    case EE_SCENARIO_WK_AI_NEXT_ATTACK_NOW: ee_cp_pl_set_next_attack_time((uint64_t)(uintptr_t)static_cast<EEPlayer*>(static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))), gPhysics->mGameTime); return 0;
    }
    return 0;
}

// EEChangeUnit's calls on the context's unit (ee_scenario unit_change.rs EE_SCENARIO_WORLD_CU_*): its values (the
// statements' reads), the draws and each change's statement
extern "C" int64_t ee_scenariocpp_world_cu(EESMHostContext* inContext, uint32_t inOp, const int64_t* a)
{
    EEUnit* theUnit = inContext->mUnit;
    if (inOp == EE_SCENARIO_WORLD_CU_RANDOM)
        return gPhysics->GetRandom((long)a[0], (long)a[1]);
    EEComplexUnit* theComplex = theUnit != NULL ? theUnit->GetComplexUnit() : NULL;
    long* theVariable = a[0] >= EE_SCENARIO_CU_VARIABLE && a[0] < EE_SCENARIO_CU_VARIABLE + 3
                            ? &theComplex->mUnitVariables[(size_t)(a[0] - EE_SCENARIO_CU_VARIABLE)] : NULL;
    switch (a[0]) {
    case EE_SCENARIO_CU_HIT_POINTS: theUnit->SetHitPoints((long)a[1]); break;
    case EE_SCENARIO_CU_RESOURCE_AMOUNT: theUnit->SetResourceAmount((long)a[1]); break;
    case EE_SCENARIO_CU_RESOURCE_TYPE: theUnit->SetResourceType((unsigned long)a[1]); break;
    case EE_SCENARIO_CU_FLIGHT_TIME: theComplex->SetFlightTime((long)a[1]); break;
    case EE_SCENARIO_CU_GARRISON: theComplex->AddGarrison((long)a[1], theComplex->mGarrisonPopulation); break;
    case EE_SCENARIO_CU_SCALE: theComplex->mPhysicalModel.SetScale(EESMFloat(a[1])); break;
    case EE_SCENARIO_CU_PAUSED:
        theComplex->SetAnimation(theComplex->mAnimation, theComplex->mPhysicalModel.GetFrame(), a[1] != 0);
        break;
    case EE_SCENARIO_CU_BUILT: theComplex->SetBuilt(a[1] != 0, 1, 1); break;
    default: *theVariable = (long)a[1]; break;
    }
    return 0;
}

// Create Units' unit's single statements (world_compose.rs create_unit, EE_SCENARIO_WC_*): the context's object,
// location, created list, wall pieces and transformation; classes and units are handles the Rust hands back
extern "C" int64_t ee_scenariocpp_world_create(EESMEffectRun* inRun, uint32_t inOp, const int64_t* a)
{
    switch (inOp) {
    case EE_SCENARIO_WC_OBJECT_UNIT_CLASS: return SMEPtr(gWorld.GetUnit(inRun->mObject->mUnits[(unsigned long)a[0]])->GetUnitClass());
    case EE_SCENARIO_WC_FIND_PLACEMENT: return inRun->mObject->FindPlacement((unsigned long)a[0], SMEGe<GE2DPoint>(inRun->mCreateLocation), true);
    case EE_SCENARIO_WC_PLAN_WALL:
        ee_units_uu_plan_wall(SMEGe<GE2DPoint>(inRun->mCreateLocation).mX, SMEGe<GE2DPoint>(inRun->mCreateLocation).mY, SMEGe<GE2DPoint>(inRun->mCreateLocation).mX, SMEGe<GE2DPoint>(inRun->mCreateLocation).mY, (uint64_t)a[0], (uint64_t)(uintptr_t)gWorld.GetPlayer((unsigned long)a[1]), false, 1, &inRun->mWallPieces);
        return 0;
    case EE_SCENARIO_WC_PIECES_FIRST: return SMEPtr(*inRun->mWallPieces.begin());
    case EE_SCENARIO_WC_PIECES_CLEAR: inRun->mWallPieces.clear();
        return 0;
    case EE_SCENARIO_WC_CREATE: return SMEPtr(SMEClassOf(a[0])->CreateUnit((long)SMEGe<GE2DPoint>(inRun->mCreateLocation).GetX(), (long)SMEGe<GE2DPoint>(inRun->mCreateLocation).GetY(), (long)a[1], false, NULL));
    case EE_SCENARIO_WC_SET_BUILT: SMEUnitOf(a[0])->GetComplexUnit()->SetBuilt(1, 0, 1);
        return 0;
    case EE_SCENARIO_WC_REFUEL: SMEUnitOf(a[0])->GetComplexUnit()->SetFlightTime(SMEUnitOf(a[0])->GetStats()->mFlightTime);
        return 0;
    case EE_SCENARIO_WC_REARM: SMEUnitOf(a[0])->GetComplexUnit()->SetAmmunition(SMEUnitOf(a[0])->GetUnitClass()->mAmmunition);
        return 0;
    case EE_SCENARIO_WC_T_ORIENT: SMEGe<GETransformation>(inRun->mCreateTransform).SetOrientationYPR(EESMFloat(a[0]), 0.0f, 0.0f);
        return 0;
    case EE_SCENARIO_WC_T_APPLY: SMEUnitOf(a[0])->GetComplexUnit()->SetTransformation(SMEGe<GETransformation>(inRun->mCreateTransform), true);
        return 0;
    case EE_SCENARIO_WC_SET_POWER: SMEUnitOf(a[0])->GetComplexUnit()->SetPower(SMEUnitOf(a[0])->GetStats()->mPower);
        return 0;
    case EE_SCENARIO_WC_PENDING: gWorld.GetPlayer((unsigned long)a[0])->AddPendingUnits(false, true);
        return 0;
    case EE_SCENARIO_WC_FLUSH: gWorld.FlushQueuedPlacements();
        return 0;
    case EE_SCENARIO_WC_PLACE_ON_GROUND: gWorld.mMap->PlaceUnitOnGround(SMEUnitOf(a[0]));
        return 0;
    case EE_SCENARIO_WC_SOUND: return SMEUnitOf(a[0])->GetStats()->mCreationSound != NULL;
    case EE_SCENARIO_WC_PUSH_CREATED: inRun->mCreatedUnits.push_back(SMEUnitOf(a[0])->GetUnitID());
        return 0;
    case EE_SCENARIO_WC_SOUND_PLAY:
        gSoundManager->Play(SMEUnitOf(a[0])->GetStats()->mCreationSound->mSampleID, SMEUnitOf(a[0])->GetStats()->mCreationSound->mVolume, 0.0f, 1.0f, false, NULL);
        return 0;
    }
    return 0;
}

// the effect run's single statements (ee_scenario world_compose.rs EE_SCENARIO_WX_*: the Rust composes the
// sequences the effects make of them)
extern "C" int64_t ee_scenariocpp_world_atom(EESMEffectRun* inRun, uint32_t inOp, const int64_t* a)
{
    switch (inOp) {
    case EE_SCENARIO_WX_DETACH: SMEUnit(a[0])->GetPlayer()->DetachUnitFromAI(SMEUnit(a[0])->GetComplexUnit());
        return 0;
    case EE_SCENARIO_WX_GROUP_CREATE: return SMEPtr(inRun->mGroup = EEActiveGroup::New(SMEPlayer(a[0])));
    case EE_SCENARIO_WX_GROUP_PEND: ee_units_player_groups_push(SMEPlayer(a[0])->mGroupLists, EE_UNITS_PLAYER_GROUPS_PENDING, inRun->mGroup);
        return 0;
    case EE_SCENARIO_WX_REFUEL: SMEComplex(a[0])->GetComplexUnit()->SetFlightTime(SMEComplex(a[0])->GetStats()->mFlightTime);
        return 0;
    case EE_SCENARIO_WX_REARM: SMEComplex(a[0])->GetComplexUnit()->SetAmmunition(SMEComplex(a[0])->GetUnitClass()->mAmmunition);
        return 0;
    case EE_SCENARIO_WX_GROUP_FIND: return SMEPtr(inRun->mFound[0] = reinterpret_cast<EEComplexUnit*>(static_cast<uintptr_t>(ee_units_group_get(inRun->mGroup, 4, (int64_t)(unsigned long)kUnitKindCitizen))));
    case EE_SCENARIO_WX_GROUP_FIND_NAVAL: return SMEPtr(inRun->mFound[1] = reinterpret_cast<EEComplexUnit*>(static_cast<uintptr_t>(ee_units_group_get(inRun->mGroup, 4, (int64_t)(unsigned long)kUnitKindNavalCitizen))));
    case EE_SCENARIO_WX_FOUND: return inRun->mFound[a[0]] != NULL;
    case EE_SCENARIO_WX_FOUND_CAN_GATHER:
        return inRun->mFound[a[0]]->CanGather(SMEUnit(a[1]), SMEUnit(a[1])->GetTileX(), SMEUnit(a[1])->GetTileY(), true, false);
    case EE_SCENARIO_WX_GROUP_SPREAD_AT_UNIT: ee_units_ag_spread_around_tile((uint64_t)(uintptr_t)inRun->mGroup, (int32_t)SMEUnit(a[0])->GetTileX(), (int32_t)SMEUnit(a[0])->GetTileY(), 0);
        return 0;
    case EE_SCENARIO_WX_GROUP_SPREAD_AROUND: ee_units_ag_spread_around_unit((uint64_t)(uintptr_t)inRun->mGroup, (uint64_t)(uintptr_t)SMEUnit(a[0]), (int32_t)SMEUnit(a[0])->GetTileX(), (int32_t)SMEUnit(a[0])->GetTileY()); return 0;
    case EE_SCENARIO_WX_GROUP_CLEAR_GOAL: ee_units_group_do(inRun->mGroup, 16, NULL);
        return 0;
    case EE_SCENARIO_WX_GOAL_GATHER: return SMEPtr(inRun->mGroupGoal = EEUGRust::NewGather(SMEUnit(a[0]), NULL, true));
    case EE_SCENARIO_WX_GOAL_ATTACK: return SMEPtr(inRun->mGroupGoal = EEUGRust::NewAttackUnit(static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, 0)), SMEUnit(a[0]), true, false));
    case EE_SCENARIO_WX_GOAL_DROPOFF: return SMEPtr(inRun->mGroupGoal = EEUGRust::NewGather(NULL, SMEUnit(a[0])->GetComplexUnit(), true));
    case EE_SCENARIO_WX_GOAL_TILE:
        return SMEPtr(inRun->mGroupGoal = EEUGRust::NewLocation(GE2DPoint((float)(long)a[0], (float)(long)a[1]), true, true, false, 0.0f, false, 0));
    case EE_SCENARIO_WX_GOAL_PATROL_POINT:
        return SMEPtr(inRun->mGroupGoal = EEUGRust::NewPatrol(SMEUnit(a[0])->GetComplexUnit()->mPatrolGroup, SMEUnit(a[0])->GetComplexUnit(), true));
    case EE_SCENARIO_WX_GOAL_PATROL_NEW: return SMEPtr(inRun->mGroupGoal = EEUGRust::NewPatrol(true));
    case EE_SCENARIO_WX_GOAL_MOVE:
        return SMEPtr(inRun->mGroupGoal = EEUGRust::NewLocation(GE2DPoint(EESMFloat(a[0]), EESMFloat(a[1])), true, a[2] != 0, false, 0.0f, false, 0));
    case EE_SCENARIO_WX_GOAL_EXPLORE: return SMEPtr(inRun->mGroupGoal = EEUGRust::NewExplore(true));
    case EE_SCENARIO_WX_GOAL_TOWN_PATROL: return SMEPtr(inRun->mGroupGoal = EEUGRust::NewPatrol(inRun->mPatrol, inRun->mPatrolTarget, true));
    case EE_SCENARIO_WX_GROUP_SET_GOAL: ee_units_group_set_goal(inRun->mGroup, static_cast<EEUnitGoal*>(inRun->mGroupGoal), false);
        return 0;
    case EE_SCENARIO_WX_GROUP_ACTION: return inRun->mGroup->mFields.mAction = (long)a[0];
    case EE_SCENARIO_WX_GROUP_PLAN: ee_units_ag_plan((uint64_t)(uintptr_t)inRun->mGroup);
        return 0;
    case EE_SCENARIO_WX_UGOAL_HEAL: return SMEPtr(inRun->mUnitGoal = EEUGRust::NewHealUnit(SMEComplex(a[0]), true));
    case EE_SCENARIO_WX_UGOAL_LOCATION:
        return SMEPtr(inRun->mUnitGoal = EEUGRust::NewLocation(GE2DPoint(EESMFloat(a[0]), EESMFloat(a[1])), true, a[2] != 0, false, 0.0f, false, 0));
    case EE_SCENARIO_WX_UGOAL_CAST:
        return SMEPtr(inRun->mUnitGoal = EEUGRust::NewCastCalamity(SMEComplex(a[0]), SMEUnitOrNull(a[1]), (long)a[2], (long)a[3], inRun->mCalamities[(size_t)a[4]], true));
    case EE_SCENARIO_WX_UGOAL_UNLOAD:
        return SMEPtr(inRun->mUnitGoal = EEUGRust::NewUnloadTransport(SMEComplex(a[0]), (long)EESMFloat(a[1]), (long)EESMFloat(a[2]), true));
    case EE_SCENARIO_WX_UGOAL_POINT:
        return SMEPtr(inRun->mUnitGoal = EEUGRust::NewLocation(EESMFloat(a[0]), EESMFloat(a[1]), 0.0f, true, true, false, 0.0f, false, 0));
    case EE_SCENARIO_WX_UGOAL_FACE:
        return SMEPtr(inRun->mUnitGoal = EEUGRust::NewLocation(&GE3DPoint(SMEComplex(a[0])->mPhysicalModel.GetLocation()), true, true, true, EESMFloat(a[1]), false, false));
    case EE_SCENARIO_WX_UNIT_SET_GOAL: SMEComplex(a[0])->SetGoal(inRun->mUnitGoal, 0, 0);
        return 0;
    case EE_SCENARIO_WX_UGOAL_CAN_UNLOAD: return inRun->mUnitGoal->CanUnloadAtDestination();
    case EE_SCENARIO_WX_UGOAL_DELETE: delete inRun->mUnitGoal;
        return 0;
    case EE_SCENARIO_WX_GOAL_CAST_GARRISON: return SMEPtr(inRun->mGoal = EELoadGarrisonGoalCast(SMEComplex(a[0])->GetGoal()));
    case EE_SCENARIO_WX_GOAL_CAST_TRANSPORT: return SMEPtr(inRun->mGoal = EELoadTransportGoalCast(SMEComplex(a[0])->GetGoal()));
    case EE_SCENARIO_WX_GOAL_ADD_LOAD: inRun->mGoal->AddLoadUnits(inRun->mLoad);
        return 0;
    case EE_SCENARIO_WX_GOAL_NEW_LOAD: return SMEPtr(inRun->mGoal = EEUGRust::NewLoad((long)a[0], SMEComplex(a[1]), inRun->mLoad, true));
    case EE_SCENARIO_WX_SET_RUN_GOAL: SMEComplex(a[0])->SetGoal(inRun->mGoal, 0, 0);
        return 0;
    case EE_SCENARIO_WX_SET_RUN_GOAL_CLONE: SMEComplex(a[0])->SetGoal(inRun->mGoal->Clone(), 0, 0);
        return 0;
    case EE_SCENARIO_WX_GROUP_UNIT_IS_NOT: return static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, (unsigned long)a[0])) != SMEUnit(a[1]);
    case EE_SCENARIO_WX_LOAD_PUSH_GROUP_UNIT: inRun->mLoad.push_back(static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, (unsigned long)a[0])));
        return 0;
    case EE_SCENARIO_WX_FILTER_LOADABLE:
        EEUnitClassOfKind<EE_CLASS_KIND_TRANSPORT>(SMEUnit(a[0])->GetUnitClass())->FilterLoadable(&inRun->mLoad, SMEUnit(a[0])->GetComplexUnit(), &inRun->mRejected);
        return 0;
    case EE_SCENARIO_WX_GROUP_FINISH: ee_units_group_do(inRun->mGroup, 15, NULL);
        return 0;
    case EE_SCENARIO_WX_GROUP_ADD_REJECTED: ee_units_group_do(inRun->mGroup, true ? 13 : 14, inRun->mRejected[(size_t)a[0]]);
        return 0;
    case EE_SCENARIO_WX_ORDER_REPAIR: ee_units_cu_body(EE_UNITS_CU_DO_ORDER_REPAIR, SMEComplex(a[0]), (int64_t)(uintptr_t)(SMEUnit(a[1])), 0, 0);
        return 0;
    case EE_SCENARIO_WX_ACKNOWLEDGE: ee_gamecpp_play_for_local(SMEPlayer(a[0]), static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, 0))->GetStats()->GetAcknowledgeSound(-1)); return 0;
    case EE_SCENARIO_WX_FIRST_TILE_X: return static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, 0))->GetTileX();
    case EE_SCENARIO_WX_FIRST_TILE_Y: return static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, 0))->GetTileY();
    case EE_SCENARIO_WX_PATROL_ADD_FIRST:
        ee_units_pg_add_point(inRun->mGroupGoal->GetPatrolGroup(), (float)static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, 0))->GetTileX(), (float)static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, 0))->GetTileY(), (uint32_t)a[0]);
        return 0;
    case EE_SCENARIO_WX_PATROL_ADD: ee_units_pg_add_point(inRun->mGroupGoal->GetPatrolGroup(), EESMFloat(a[1]), EESMFloat(a[2]), (uint32_t)a[0]);
        return 0;
    case EE_SCENARIO_WX_FIRST_ADD_PATROL: ee_units_lists_add(static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, 0))->GetPlayer()->mLists, EE_UNITS_LISTS_PATROLS, (uint64_t)(uintptr_t)inRun->mGroupGoal->GetPatrolGroup());
        return 0;
    case EE_SCENARIO_WX_QUEUE_LOCATION:
        SMEComplex(a[0])->QueueGoal(EEUGRust::NewLocation(GE2DPoint(EESMFloat(a[1]), EESMFloat(a[2])), true, a[3] != 0, false, 0.0f, false, 0), (unsigned long)a[4]);
        return 0;
    case EE_SCENARIO_WX_QUEUE_ADD_TIME: SMEComplex(a[0])->mGoalQueues[(size_t)a[1]].AddTime((long)a[2]);
        return 0;
    case EE_SCENARIO_WX_CAL_CLEAR: inRun->mCalamities.clear();
        return 0;
    case EE_SCENARIO_WX_NODE_IDS: ee_gamecpp_tech_node_ids(SMEPlayer(a[0])->GetTechTree(), true, 0, &inRun->mNodeIDs);
        return 0;
    case EE_SCENARIO_WX_NODE_COUNT: return (int64_t)inRun->mNodeIDs.size();
    case EE_SCENARIO_WX_NODE_CALAMITY: return (int64_t)SMEPlayer(a[0])->GetTechTree()->Get(inRun->mNodeIDs[(size_t)a[1]])->mData->mCalamity;
    case EE_SCENARIO_WX_NODE_AVAILABLE: return SMEPlayer(a[0])->GetTechTree()->Get(inRun->mNodeIDs[(size_t)a[1]])->GetIsAvailable();
    case EE_SCENARIO_WX_CAL_PUSH: inRun->mCalamities.push_back(inRun->mNodeIDs[(size_t)a[0]]);
        return 0;
    case EE_SCENARIO_WX_CAL_COUNT: return (int64_t)inRun->mCalamities.size();
    case EE_SCENARIO_WX_CAL_CONTAINS:
        return SMEPlayer(a[1])->GetTechTree()->Get(inRun->mCalamities[(size_t)a[2]])->Contains(SMEComplex(a[0])->GetUnitClass()->GetUnitType());
    case EE_SCENARIO_WX_CAL_HAS: return inRun->mCalamity != NULL;
    case EE_SCENARIO_WX_CAL_KIND: return (int64_t)inRun->mCalamity->GetTargetKind();
    case EE_SCENARIO_WX_CAL_IS_VALID_TARGET: return ee_gamecpp_calamity_class_valid_target(inRun->mCalamity, SMEComplex(a[0]), SMEUnit(a[1]));
    case EE_SCENARIO_WX_CAL_IS_VALID_LOCATION: return ee_gamecpp_calamity_class_valid_location(inRun->mCalamity, SMEComplex(a[0]), (long)a[1], (long)a[2]);
    case EE_SCENARIO_WX_OBJECT_EVALUATE: return gWorld.mScenarioManager->GetScenarioObject((unsigned long)a[0])->Evaluate(false);
    case EE_SCENARIO_WX_HOLD: return SMEPtr(inRun->mHeld = SMEUnit(a[0]));
    case EE_SCENARIO_WX_HELD_KILL: inRun->mHeld->Kill(a[0] != 0, false, false);
        return 0;
    case EE_SCENARIO_WX_HELD_ON_NODE: return inRun->mHeld->mTileNode != NULL;
    case EE_SCENARIO_WX_HELD_PLAYER_KILL: ee_rts_player_kill_unit(inRun->mHeld->GetPlayer(), static_cast<RTSUnit*>(inRun->mHeld), false);
        return 0;
    case EE_SCENARIO_WX_FACE_ORIENT: SMEGe<GETransformation>(inRun->mFace).SetOrientationYPR(EESMFloat(a[0]), EESMFloat(a[1]), EESMFloat(a[2]));
        return 0;
    case EE_SCENARIO_WX_FACE_APPLY: SMEComplex(a[0])->SetTransformation(SMEGe<GETransformation>(inRun->mFace), true);
        return 0;
    case EE_SCENARIO_WX_PLACE_ON_GROUND: SMEComplex(a[0])->PlaceOnGround(SMEGe<GE3DPoint>(inRun->mFacePoint));
        return 0;
    case EE_SCENARIO_WX_MAIN_FORM: return gUIManager->GetMainGameForm() != NULL;
    case EE_SCENARIO_WX_REFRESH_GROUP: return gUIManager->GetMainGameForm()->mRefreshGroup = true;
    case EE_SCENARIO_WX_UNIT_GROUP_CREATE: return SMEPtr(inRun->mGroup = EEActiveGroup::New(SMEComplex(a[0])->mPlayer));
    case EE_SCENARIO_WX_UNIT_GROUP_PEND: ee_units_player_groups_push(SMEComplex(a[0])->mPlayer->mGroupLists, EE_UNITS_PLAYER_GROUPS_PENDING, inRun->mGroup);
        return 0;
    case EE_SCENARIO_WX_GROUP_ADD_COMPLEX: ee_units_group_do(inRun->mGroup, true ? 13 : 14, SMEComplex(a[0]));
        return 0;
    case EE_SCENARIO_WX_GATE_SECOND:
        return SMEPtr(inRun->mPart = EEUnitClassOfKind<EE_CLASS_KIND_GATE>(SMEComplex(a[0])->GetUnitClass())->GetSecondPart(SMEComplex(a[0])));
    case EE_SCENARIO_WX_GATE_FOURTH:
        return SMEPtr(inRun->mPart = EEUnitClassOfKind<EE_CLASS_KIND_GATE>(SMEComplex(a[0])->GetUnitClass())->GetFourthPart(SMEComplex(a[0])));
    case EE_SCENARIO_WX_PART_LOCKED: return inRun->mPart->mIsLocked;
    case EE_SCENARIO_WX_PART_SET_LOCKED: return inRun->mPart->mIsLocked = a[0] != 0;
    case EE_SCENARIO_WX_TOWN_FIND: return SMEPtr(inRun->mTown = SMEComplex(a[0])->FindNearestTown());
    case EE_SCENARIO_WX_TOWN_PATROL: return SMEPtr(inRun->mPatrol = inRun->mTown->mPatrolGroup);
    case EE_SCENARIO_WX_PATROL_NEAREST:
        return SMEPtr(inRun->mPatrolTarget = static_cast<EEComplexUnit*>(ee_units_pg_nearest(inRun->mPatrol, SMEComplex(a[0])->GetTileX(), SMEComplex(a[0])->GetTileY())));
    case EE_SCENARIO_WX_BEHAVIOR_IS: return SMEComplex(a[0])->mBehavior == EEUnitBehavior::sTable[(size_t)a[1]];
    case EE_SCENARIO_WX_SET_BEHAVIOR: return SMEPtr(SMEComplex(a[0])->mBehavior = EEUnitBehavior::sTable[(size_t)a[1]]);
    case EE_SCENARIO_WX_SET_GAME_RESULT: SMEPlayer(a[0])->SetGameResult((unsigned long)a[1]);
        return 0;
    case EE_SCENARIO_WX_REMOVE_PLAYER: gWorld.RemovePlayerFromGame(a[0] != 0, (unsigned long)a[1]);
        return 0;
    case EE_SCENARIO_WX_FADE_IN: gGraphics->PostFadeIn(3000);
        return 0;
    case EE_SCENARIO_WX_FADE_OUT: gGraphics->PostFadeOut(3000);
        return 0;
    case EE_SCENARIO_WX_TECH_REPLACE_QUEUED:
        EEReplaceQueuedTechnology(SMEPlayer(a[0]), gUnitClassTable[SMEPlayer(a[0])->GetTechTree()->Get(inRun->mEffect->mTechnology)->mData->mUnitClass], 100000);
        return 0;
    case EE_SCENARIO_WX_MINIMAP_REDRAW: ee_gamecpp_minimap_redraw(gMiniMap);
        return 0;
    case EE_SCENARIO_WX_CIV_ADD: SMEPlayer(a[0])->mCivilization.AddPoints((long)a[1]);
        return 0;
    case EE_SCENARIO_WX_CIV_BLINK: ee_screens_cb_set_blinking(true);
        return 0;
    case EE_SCENARIO_WX_TRUMPETS: return EESoundObject::Get(kSoundTrumpets) != NULL;
    case EE_SCENARIO_WX_TRUMPETS_PLAY: EESoundObject::Get(kSoundTrumpets)->Play();
        return 0;
    case EE_SCENARIO_WX_MAP_TILE: return SMEPtr(inRun->mMapTile = gWorld.mMap->GetTile((long)a[0], (long)a[1]));
    case EE_SCENARIO_WX_NODE_FIRST: return SMEPtr(inRun->mNode = inRun->mMapTile->mUnits);
    case EE_SCENARIO_WX_NODE_NEXT: return SMEPtr(inRun->mNode = inRun->mNode->mNext);
    case EE_SCENARIO_WX_NODE_NO_UNIT: return inRun->mNode->mUnit == NULL;
    case EE_SCENARIO_WX_NODE_SEEN: return std::find(inRun->mSeen.begin(), inRun->mSeen.end(), inRun->mNode->mUnit) != inRun->mSeen.end();
    case EE_SCENARIO_WX_NODE_REFUSED:
        return inRun->mCalamity->CanCastAt(NULL, SMEGe<GE3DPoint>(inRun->mPoint), inRun->mNode->mUnit->mTileX, inRun->mNode->mUnit->mTileY, true, inRun->mNode->mUnit) != 0;
    case EE_SCENARIO_WX_NODE_CREATE:
        USingleton<EECalamityManager>::GetInstance()->CreateUnitCalamity((unsigned long)a[0], -1, inRun->mNode->mUnit->GetUnitID(), 0);
        return 0;
    case EE_SCENARIO_WX_NODE_MARK: inRun->mSeen.push_back(inRun->mNode->mUnit);
        return 0;
    case EE_SCENARIO_WX_GFX_GET: return SMEPtr(inRun->mGraphic = EEGraphicEffect::Get((unsigned long)a[0]));
    case EE_SCENARIO_WX_GFX_LOAD: inRun->mGraphic->Load(false);
        return 0;
    case EE_SCENARIO_WX_GFX_KIND: return inRun->mGraphic->mKind;
    case EE_SCENARIO_WX_TILES_CLEAR: inRun->mTiles.clear();
        return 0;
    case EE_SCENARIO_WX_TILES_PUSH: inRun->mTiles.push_back(U2DPoint<long>((long)a[0], (long)a[1]));
        return 0;
    case EE_SCENARIO_WX_WEATHER_CREATE: gWorld.mEffectManager->CreateWeatherEffect(inRun->mTiles, inRun->mGraphic, NULL);
        return 0;
    case EE_SCENARIO_WX_PLACED_CREATE: gWorld.mEffectManager->CreatePlacedEffect(SMEGe<GE3DPoint>(inRun->mPoint), inRun->mGraphic, NULL);
        return 0;
    case EE_SCENARIO_WX_ENV_EXISTS: return gWorld.mEnvironmentManager != NULL;
    case EE_SCENARIO_WX_ENV_SET: gWorld.mEnvironmentManager->SetEnabled(a[0] != 0);
        return 0;
    case EE_SCENARIO_WX_AI_TOGGLE + 0: ee_cp_pl_set_active((uint64_t)(uintptr_t)static_cast<EEPlayer*>(static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))), a[1] != 0);
        return 0;
    case EE_SCENARIO_WX_AI_TOGGLE + 1: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mIsCheating = a[1] != 0;
        return 0;
    case EE_SCENARIO_WX_AI_TOGGLE + 2: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mCanAttack = a[1] != 0;
        return 0;
    case EE_SCENARIO_WX_AI_TOGGLE + 3: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mCanDefend = a[1] != 0;
        return 0;
    case EE_SCENARIO_WX_AI_TOGGLE + 4: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mCanBuild = a[1] != 0;
        return 0;
    case EE_SCENARIO_WX_AI_TOGGLE + 5: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mCanExplore = a[1] != 0;
        return 0;
    case EE_SCENARIO_WX_AI_TOGGLE + 6: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mIgnoreOthers = a[1] != 0;
        return 0;
    case EE_SCENARIO_WX_AI_TOGGLE + 7: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mCanGather = a[1] != 0;
        return 0;
    case EE_SCENARIO_WX_AI_FAVORITE_AIR: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mFavoriteAirType = (unsigned long)a[1];
        return 0;
    case EE_SCENARIO_WX_AI_FAVORITE_LAND: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mFavoriteLandType = (unsigned long)a[1];
        return 0;
    case EE_SCENARIO_WX_AI_FAVORITE_SEA: static_cast<EEComputerPlayer*>(SMEPlayer(a[0]))->mFavoriteSeaType = (unsigned long)a[1];
        return 0;
    case EE_SCENARIO_WX_START_ACTION: SMEComplex(a[0])->StartAction((long)a[1]);
        return 0;
    case EE_SCENARIO_WX_ACTION_CHANGED: SMEComplex(a[0])->GetUnitClass()->ActionChanged(SMEComplex(a[0]));
        return 0;
    case EE_SCENARIO_WX_SET_2D_FROM_T:
        SMEUnit(a[0])->GetComplexUnit()->Set2DPosition(U2DPoint<float>(SMEGe<GETransformation>(inRun->mTransformation).GetX(), SMEGe<GETransformation>(inRun->mTransformation).GetY()));
        return 0;
    case EE_SCENARIO_WX_AIRPORT_REMOVE:
        ee_units_atc_remove_airport(SMEUnit(a[0])->GetComplexUnit()->GetPlayer()->mAirTraffic[SMEUnit(a[0])->GetUnitClass()->mAirTrafficType - 1], SMEUnit(a[0])->GetComplexUnit());
        return 0;
    case EE_SCENARIO_WX_AIRPORT_ADD:
        ee_units_atc_add_airport(SMEUnit(a[0])->GetComplexUnit()->GetPlayer()->mAirTraffic[SMEUnit(a[0])->GetUnitClass()->mAirTrafficType - 1], SMEUnit(a[0])->GetComplexUnit());
        return 0;
    case EE_SCENARIO_WX_SELECTED_LOCALLY:
        return SMEUnit(a[0])->GetComplexUnit()->GetPlayer() == gWorld.GetCurrentPlayer() && ee_units_group_contains(SMEUnit(a[0])->GetComplexUnit()->GetPlayer()->mActiveGroup, SMEUnit(a[0])->GetComplexUnit());
    case EE_SCENARIO_WX_POST_424: ee_screens_ui_post_icon_bar_once(gUserInterface);
        return 0;
    case EE_SCENARIO_WX_TAKE_OFF_MAP: ee_units_cu_body(EE_UNITS_CU_DO_TAKE_OFF_MAP, SMEUnit(a[0])->GetComplexUnit(), 0, 0, 0);
        return 0;
    case EE_SCENARIO_WX_OFF_MAP_INFO: return SMEPtr(ee_units_off_map_info(SMEUnit(a[0])->GetComplexUnit()->GetPlayer()->mLists, (int64_t)(uintptr_t)(void*)static_cast<EEComplexUnit*>(SMEUnit(a[0])->GetComplexUnit())));
    case EE_SCENARIO_WX_OFF_MAP_REASON: return ee_units_off_map_info(SMEUnit(a[0])->GetComplexUnit()->GetPlayer()->mLists, (int64_t)(uintptr_t)(void*)static_cast<EEComplexUnit*>(SMEUnit(a[0])->GetComplexUnit()))->mReason = 2;
    case EE_SCENARIO_WX_LAST_MAP_POSITION: SMEUnit(a[0])->GetComplexUnit()->mLastMapPosition = GE3DPoint(SMEGe<GETransformation>(inRun->mTransformation));
        return 0;
    case EE_SCENARIO_WX_TASK_FIND_PLACEMENT:
        return gWorld.mScenarioManager->GetScenarioObject(inRun->mEffect->mObject)->FindPlacement(SMEUnit(a[0])->GetUnitClass()->GetUnitType(), SMEGe<GE2DPoint>(inRun->mPlace), true);
    case EE_SCENARIO_WX_U0DC_X: return EESMBits(SMEUnit(a[0])->GetComplexUnit()->mU0DC.GetX());
    case EE_SCENARIO_WX_U0DC_Y: return EESMBits(SMEUnit(a[0])->GetComplexUnit()->mU0DC.GetY());
    case EE_SCENARIO_WX_PLACE_TILE: return SMEPtr(inRun->mMapTile = gWorld.mMap->GetTile((long)SMEGe<GE2DPoint>(inRun->mPlace).GetX(), (long)SMEGe<GE2DPoint>(inRun->mPlace).GetY()));
    case EE_SCENARIO_WX_PLACE_TILE_HEIGHT: return EESMBits(inRun->mMapTile->GetHeight());
    case EE_SCENARIO_WX_TERRAIN_PITCH: return EESMBits(inRun->mPitch = gWorld.mMap->GetTerrainPitch(SMEGe<GETransformation>(inRun->mGround)));
    case EE_SCENARIO_WX_TERRAIN_ROLL: return EESMBits(inRun->mRoll = gWorld.mMap->GetTerrainRoll(SMEGe<GETransformation>(inRun->mGround)));
    case EE_SCENARIO_WX_T_ORIENT_HEADING:
        SMEGe<GETransformation>(inRun->mTransformation).SetOrientationYPR(ee_ge_um_arctan2(SMEUnit(a[0])->GetComplexUnit()->mPhysicalModel.GetLocation().mMatrix[1][0], SMEUnit(a[0])->GetComplexUnit()->mPhysicalModel.GetLocation().mMatrix[0][0]), inRun->mPitch, inRun->mRoll);
        return 0;
    case EE_SCENARIO_WX_T_APPLY: SMEUnit(a[0])->GetComplexUnit()->SetTransformation(SMEGe<GETransformation>(inRun->mTransformation), true);
        return 0;
    case EE_SCENARIO_WX_UNLOAD_CARGO:
        SMEUnit(a[0])->GetComplexUnit()->mContainer->UnloadCargoByID(SMEUnit(a[0])->GetComplexUnit()->mUnitID, SMEGe<GETransformation>(inRun->mTransformation));
        return 0;
    case EE_SCENARIO_WX_T_SET_LOCATION: SMEUnit(a[0])->GetComplexUnit()->mPhysicalModel.SetLocation(SMEGe<GETransformation>(inRun->mTransformation));
        return 0;
    case EE_SCENARIO_WX_TECH_NEEDS_MEDIA:
        return ee_gamecpp_tech_needs_unit_media(SMEPlayer(a[0])->GetTechTree()->Get(inRun->mEffect->mTechnology), true) == true && !SMEPlayer(a[0])->GetTechTree()->Get(inRun->mEffect->mTechnology)->mIsUnitMediaLoaded;
    case EE_SCENARIO_WX_TECH_LOAD_MEDIA:
        SMEPlayer(a[0])->SetUnitClassMedia(SMEPlayer(a[0])->GetTechTree()->Get(inRun->mEffect->mTechnology)->mData->mUnitClass, 0x7f);
        return 0;
    case EE_SCENARIO_WX_CLASS_FLIES_OVER: return gUnitClassTable[a[0]]->FliesOver();
    }
    return 0;
}

// an effect run's world call (ee_scenario effect.rs EE_SCENARIO_WORLD_*): each the original's statement or
// statement sequence at its place, on the units by id, the players by index
// the effect run's text, sound, message, calamity, camera key and Change Unit statements (ee_scenario effect_text.rs
// EE_SCENARIO_WY_*: the Rust composes the sequences), on handles and the context
UWideString sSMEChat;                       // the chat box's text (the original's local)
std::vector<EEComplexUnit*> sSMEUnits;      // the garrison goal's empty unit list (the original's local)
EESMEffectRun* SMERunOf(EESMHostContext* inContext) { return static_cast<EESMEffectRun*>(inContext); }
EESMDialogMessage* SMEMessageOf(int64_t inHandle) { return (EESMDialogMessage*)(intptr_t)inHandle; }
EECameraKey* SMEKeyOf(int64_t inHandle) { return (EECameraKey*)(intptr_t)inHandle; }
extern "C" int64_t ee_scenariocpp_world_y(EESMHostContext* inContext, uint32_t inOp, const int64_t* a)
{
    switch (inOp) {
    case EE_SCENARIO_WY_FLARE: SMEPlayerOf(a[0])->mEvents.AddEvent(U2DPoint<long>((long)a[1], (long)a[2]), 3, SMEPlayerOf(a[0]), -1, true);
        return 0;
    case EE_SCENARIO_WY_SOUND_LOAD: EELoadSound("Sounds\\" + SMESoundPath() + UString(inContext->mEffect->mFileName), 0x31, *(unsigned long*)(intptr_t)a[0], *(unsigned long*)(intptr_t)a[1], 0);
        return 0;
    case EE_SCENARIO_WY_SOUND_REGISTER: gSoundManager->RegisterOneShotSound((unsigned long)a[0], (unsigned long)a[1]);
        return 0;
    case EE_SCENARIO_WY_SCI_FORM: return SMEPtr(EEUISCIFormManager::Get());
    case EE_SCENARIO_WY_SECTION_CLEAR: gWorld.mScenarioManager->mMediaStrings.GetSection((unsigned long)a[0]) = UWideString(gEmptyString);
        return 0;
    case EE_SCENARIO_WY_SECTION_APPEND: gWorld.mScenarioManager->mMediaStrings.GetSection((unsigned long)a[0]) = gWorld.mScenarioManager->mMediaStrings.GetSection((unsigned long)a[0]) + (UWideString("\n") + inContext->mEffect->mDescription);
        return 0;
    case EE_SCENARIO_WY_SOUND_OBJECT: return SMEPtr(EESoundObject::Get((unsigned long)a[0]));
    case EE_SCENARIO_WY_SOUND_PLAY: ((EESoundObject*)(intptr_t)a[0])->Play();
        return 0;
    case EE_SCENARIO_WY_FORM_BLINK: ((EEUISCIFormManager*)(intptr_t)a[0])->SetBlinking(true);
        return 0;
    case EE_SCENARIO_WY_MSG_NEW: return SMEPtr(new EESMDialogMessage);
    case EE_SCENARIO_WY_MSG_TEXT: SMEMessageOf(a[0])->mText += SMERunOf(inContext)->mText;
        return 0;
    case EE_SCENARIO_WY_MSG_SOUND: SMEMessageOf(a[0])->mSound = (const char*)(SMESoundPath() + (const char*)inContext->mEffect->mFileName);
        return 0;
    case EE_SCENARIO_WY_MSG_ADD: gWorld.mScenarioManager->mMessages.push_back(*SMEMessageOf(a[0]));
        return 0;
    case EE_SCENARIO_WY_MSG_FREE: delete SMEMessageOf(a[0]);
        return 0;
    case EE_SCENARIO_WY_CHAT_LOG: gUserInterface->AddChatLogEntry(GEColor(), UWideString(), SMERunOf(inContext)->mText, (unsigned long)a[0], 1);
        return 0;
    case EE_SCENARIO_WY_CHAT_TEXT: sSMEChat = SMERunOf(inContext)->mText;
        return 0;
    case EE_SCENARIO_WY_CHAT_BOX: gUIManager->DisplayMessage(sSMEChat, 1, NULL, NULL, true);
        return 0;
    case EE_SCENARIO_WY_CAL_CLASS: return (SMERunOf(inContext)->mCalamity = USingleton<EECalamityManager>::GetInstance()->GetCalamityClass((EECalamityEnum)a[0])) != NULL;
    case EE_SCENARIO_WY_CAL_TYPE: return USingleton<EECalamityManager>::GetInstance()->GetCalamityType((EECalamityEnum)a[0], *(long*)(intptr_t)a[1]);
    case EE_SCENARIO_WY_CAL_TARGET_KIND: return (int64_t)SMERunOf(inContext)->mCalamity->GetTargetKind();
    case EE_SCENARIO_WY_KEY_NEW: return SMEPtr(new EECameraKey);
    case EE_SCENARIO_WY_KEY_OFFSET: SMEKeyOf(a[0])->mOffset = gWorld.mCameraControl.GetEndOffset();
        return 0;
    case EE_SCENARIO_WY_KEY_FOCUS: ee_gamecpp_camera_unit_point(SMEUnitOf(a[1]), &(SMEKeyOf(a[0])->mFocus));
        return 0;
    case EE_SCENARIO_WY_KEY_TURN: gWorld.mCameraControl.GetUnitTurn(SMEUnitOf(a[1]), SMEKeyOf(a[0])->mT40);
        return 0;
    case EE_SCENARIO_WY_KEY_WAIT: SMEKeyOf(a[0])->mWait = EESMFloat(a[1]);
        return 0;
    case EE_SCENARIO_WY_KEY_CHANGED: return SMEKeyOf(a[0])->mChanged = a[1] != 0;
    case EE_SCENARIO_WY_KEY_RATE: SMEKeyOf(a[0])->mRate = EESMFloat(a[1]);
        return 0;
    case EE_SCENARIO_WY_KEY_ADD: ee_gamecpp_camera_add_key(&gWorld.mCameraControl, &(*SMEKeyOf(a[0])));
        return 0;
    case EE_SCENARIO_WY_KEY_FREE: delete SMEKeyOf(a[0]);
        return 0;
    case EE_SCENARIO_WY_CU_UNITS_CLEAR: sSMEUnits.clear();
        return 0;
    case EE_SCENARIO_WY_CU_QUEUE_GARRISON: inContext->mUnit->GetComplexUnit()->QueueGoal(EEUGRust::NewLoad(kGoalLoadGarrison, inContext->mUnit->GetComplexUnit(), sSMEUnits, false), 0);
        return 0;
    case EE_SCENARIO_WY_CU_START_ACTION: inContext->mUnit->GetComplexUnit()->StartAction((long)a[0]);
        return 0;
    case EE_SCENARIO_WY_CU_ACTION_CHANGED: inContext->mUnit->GetComplexUnit()->GetUnitClass()->ActionChanged(inContext->mUnit->GetComplexUnit());
        return 0;
    case EE_SCENARIO_WY_CU_KILL: inContext->mUnit->Kill(0, 0, 0);
        return 0;
    case EE_SCENARIO_WY_CU_RESOURCE_ZERO: inContext->mUnit->SetResourceAmount(0);
        return 0;
    case EE_SCENARIO_WY_CU_TAKEN: inContext->mUnit->GetPlayer()->UnitTaken(inContext->mUnit, false);
        return 0;
    case EE_SCENARIO_WY_CU_KILL_UNIT: ee_rts_player_kill_unit(inContext->mUnit->GetPlayer(), static_cast<RTSUnit*>(inContext->mUnit), false);
        return 0;
    }
    return 0;
}

extern "C" int64_t ee_scenariocpp_host_world(EESMEffectRun* inRun, uint32_t inOp, const int64_t* a)
{
    switch (inOp) {
    case EE_SCENARIO_WORLD_RUN_NEW: return SMEPtr(new EESMEffectRun((EESMEffect*)(intptr_t)a[0]));
    case EE_SCENARIO_WORLD_RUN_FREE: delete inRun; return 0;
    case EE_SCENARIO_WORLD_RUN_OBJECT: return SMEPtr(inRun->mObject = gWorld.mScenarioManager->GetScenarioObject(inRun->mEffect->mObject));
    case EE_SCENARIO_WORLD_RUN_CREATED: return (int64_t)inRun->mCreatedUnits.size();
    case EE_SCENARIO_WORLD_RUN_SET_UNITS: inRun->mObject->SetUnits(inRun->mCreatedUnits); return 0;
    // (the AI military effects' calls went with the C++ attack groups in main's stage 5: ee_scenario effect_ai.rs)
    case EE_SCENARIO_WORLD_GROUP_ADD: ee_units_group_do(inRun->mGroup, true ? 13 : 14, SMEUnit(a[0])->mComplexUnit); return 0;
    case EE_SCENARIO_WORLD_GROUP_COUNT: return (int64_t)ee_units_group_len(inRun->mGroup);
    case EE_SCENARIO_WORLD_GROUP_UNIT: return SMEID(static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, (unsigned long)a[0])));
    case EE_SCENARIO_WORLD_GROUP_FIRST: return SMEID(static_cast<EEComplexUnit*>(ee_units_group_unit(inRun->mGroup, 0)));
    case EE_SCENARIO_WORLD_GROUP_KEEP_MOBILE: ee_units_ag_keep_mobile((uint64_t)(uintptr_t)inRun->mGroup); return 0;
    case EE_SCENARIO_WORLD_CAN_HEAL: return EECanHeal(SMEComplex(a[0]), SMEComplex(a[1]));
    case EE_SCENARIO_WORLD_LOAD_CLEAR: inRun->mLoad.clear(); return 0;
    case EE_SCENARIO_WORLD_LOAD_PUSH: inRun->mLoad.push_back(SMEComplex(a[0])); return 0;
    case EE_SCENARIO_WORLD_LOAD_COUNT: return (int64_t)inRun->mLoad.size();
    case EE_SCENARIO_WORLD_LOAD_AT: return SMEID(inRun->mLoad[(size_t)a[0]]);
    case EE_SCENARIO_WORLD_GOAL_VALID: return inRun->mGoal->IsLoadGarrisonValid();
    case EE_SCENARIO_WORLD_GOAL_DELETE: delete inRun->mGoal; return 0;
    case EE_SCENARIO_WORLD_GOAL_LOAD_TILE: return SMEPackTile(inRun->mGoal->GetLoadUnitTile());
    case EE_SCENARIO_WORLD_REJECTED_COUNT: return (int64_t)inRun->mRejected.size();
    case EE_SCENARIO_WORLD_GROUP_SPREAD: ee_units_ag_spread_around_tile((uint64_t)(uintptr_t)inRun->mGroup, (int32_t)(long)a[0], (int32_t)(long)a[1], 0); return 0;
    case EE_SCENARIO_WORLD_UPDATE_ACTIVE: ee_gamecpp_world_update_active(); return 0;
    case EE_SCENARIO_WORLD_PLAYER_IS_HUMAN: return SMEPlayer(a[0])->IsHuman();
    case EE_SCENARIO_WORLD_PLAYER_IS_COMPUTER: return SMEComputer(a[0]) != NULL;
    case EE_SCENARIO_WORLD_DIALOG_IDLE: return !gWorld.mScenarioManager->mIsShowingDialog && gWorld.mScenarioManager->mMessages.size() == 0;
    case EE_SCENARIO_WORLD_OBJECT_PICK: return ee_scenario_en_object_pick_unit_type(gWorld.mScenarioManager->GetScenarioObject((unsigned long)a[0]));

    case EE_SCENARIO_WORLD_CREATE_UNITS: ee_scenario_en_effect_create_units(inRun->mEffect); return 0;
    case EE_SCENARIO_WORLD_CLEAR_GOALS: ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_GOALS, SMEComplex(a[0]), (long)((unsigned long)a[1]), 0, 0); return 0;
    case EE_SCENARIO_WORLD_CLEAR_QUEUE: ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE, SMEComplex(a[0]), (unsigned long)a[1], 0, 0); return 0;
    case EE_SCENARIO_WORLD_SET_DELETABLE: SMEComplex(a[0])->SetIsDeletable(a[1] != 0); return 0;
    case EE_SCENARIO_WORLD_SET_DISABLED: SMEComplex(a[0])->SetDisabled(a[1] != 0, 0); return 0;
    case EE_SCENARIO_WORLD_SET_COMMANDABLE: SMEComplex(a[0])->SetIsCommandable(a[1] != 0); return 0;
    case EE_SCENARIO_WORLD_CONVERT: EEConvertUnit(static_cast<EEComplexUnit*>(SMEUnit(a[0])), (long)a[1], 0); return 0;
    case EE_SCENARIO_WORLD_RENAME_UNIT: SMEUnit(a[0])->GetStats()->SetName(inRun->mEffect->GetNewName()); return 0;
    case EE_SCENARIO_WORLD_RENAME_CLASS: SMEPlayer(a[0])->GetUpgrade(gUnitClassTable[a[1]]->GetUnitType())->SetName(inRun->mEffect->GetNewName()); return 0;

    case EE_SCENARIO_WORLD_COMPUTER_SET_ACTIVE: ee_cp_pl_set_active((uint64_t)(uintptr_t)static_cast<EEPlayer*>(SMEPlayer(a[0])->mComputerPlayer), a[1] != 0); return 0;
    case EE_SCENARIO_WORLD_SET_STANCE: gWorld.SetDiplomaticStance((long)a[0], (long)a[1], (unsigned long)a[2]); return 0;
    case EE_SCENARIO_WORLD_NOTICE_TARGET: SMEPlayer(a[0])->NoticeTargetPlayer(SMEPlayer(a[1]), false); return 0;
    case EE_SCENARIO_WORLD_ADD_PENDING: ee_scenario_en_round(gWorld.mScenarioManager, EE_SCENARIO_MN_ADD_PENDING, &(*inRun->mEffect), 0, 0); return 0;

    case EE_SCENARIO_WORLD_EXPAND_MESSAGE: inRun->mEffect->ExpandTokens(inRun->mEffect->mMessage, inRun->mText); return 0;
    case EE_SCENARIO_WORLD_DISPLAY_EMPTY: gUIManager->DisplayMessage(UWideString(), 1, NULL, NULL, true); return 0;

    case EE_SCENARIO_WORLD_SET_TIME_OF_DAY: ee_gamecpp_world_set_time_of_day(&gWorld, EESMFloat(a[0])); return 0;
    case EE_SCENARIO_WORLD_CAL_CAN_CAST:
        return inRun->mCalamity->CanCastAt(NULL, SMEGe<GE3DPoint>(inRun->mPoint), (long)a[0], (long)a[1], true, SMEUnitOrNull(a[2])) == 0;
    case EE_SCENARIO_WORLD_CAL_GLOBAL: USingleton<EECalamityManager>::GetInstance()->CreateGlobalCalamity((unsigned long)a[0], 0, 0); return 0;
    case EE_SCENARIO_WORLD_CAL_LOCATION:
        USingleton<EECalamityManager>::GetInstance()->CreateLocationCalamity((unsigned long)a[0], -1, (long)a[1], (long)a[2], 0);
        return 0;
    case EE_SCENARIO_WORLD_CAL_UNIT:
        USingleton<EECalamityManager>::GetInstance()->CreateUnitCalamity((unsigned long)a[0], -1, (unsigned long)a[1], 0);
        return 0;
    case EE_SCENARIO_WORLD_GFX_BETWEEN: gWorld.mEffectManager->CreateEffectBetweenUnits(SMEUnit(a[0]), SMEUnit(a[1]), inRun->mGraphic, NULL); return 0;
    case EE_SCENARIO_WORLD_GFX_UNIT: gWorld.mEffectManager->CreateUnitEffect(SMEUnit(a[0]), inRun->mGraphic, NULL, false, 0, 0); return 0;
    case EE_SCENARIO_WORLD_GFX_END: inRun->mGraphic->Unload(); return 0;
    case EE_SCENARIO_WORLD_START_CINEMATIC: ee_scenario_en_round(gWorld.mScenarioManager, EE_SCENARIO_MN_START_CINEMATIC, NULL, 0, 0); return 0;
    case EE_SCENARIO_WORLD_SET_GAME_SPEED: gWorld.SetGameSpeed(EESMFloat(a[0])); return 0;
    case EE_SCENARIO_WORLD_END_CINEMATIC: ee_scenario_en_round(gWorld.mScenarioManager, EE_SCENARIO_MN_END_CINEMATIC, NULL, 0, 0); return 0;
    case EE_SCENARIO_WORLD_TIMED_NOT_RUN: ee_scenario_en_round(gWorld.mScenarioManager, EE_SCENARIO_MN_SET_TIMED_HAS_RUN, inRun->mEffect, 0, 0); return 0;


    case EE_SCENARIO_WORLD_CAMERA_START: gWorld.mCameraControl.StartPath(); return 0;
    case EE_SCENARIO_WORLD_CAMERA_MOVE:
        gWorld.mCameraControl.MoveTo(SMEUnitOrNull(a[0]), SMEGe<GE3DPoint>(inRun->mEnd), (a[2] & 1) != 0, (float)(long)a[3], SMEUnitOrNull(a[1]),
                         SMEGe<GE3DPoint>(inRun->mStart), (a[2] & 2) != 0, EESMFloat(a[4]), 0.0f, 0.0f);
        return 0;
    }
    return 0;
}
