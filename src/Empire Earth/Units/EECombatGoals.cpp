// New (port): the plain reads of the goals' and shots' trigger tests and of the goals' steps (ee/EECombatGoals.h;
// rust/crates/ee_sim/src/combat/goals.rs; docs/RUST_PLAN.md R5b.2, sixth round), the hosts of the Rust tests and steps
// (each lazy read and each operation the original's statement), and their CBTC/CBGS capture records.
// Every read here is a field or a trivial accessor: no side effect, no random draw, nothing the test would not
// survive reading early; a missing unit, target, player or class leaves its fields 0.
#include <windows.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>

#include "lle/LowLevelEngine.h"
#include "lle/GETerrainMesh.h"

#include "ee/EEPlayer.h"
#include "ee/EEUnitGoal.h"
#include "ee/EEUnitClassKinds.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEAreaUtilities.h"
#include "ee/EECombatGoals.h"
#include "ee/EEUnitUtilities.h"
#include "ee/EEUnitSetManager.h"
#include "ee/RTSWorld.h"
#include "ee/EEWorld.h"
#include "ee/EEMap.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EERulesWorld.h"
#include "ee/EEUnitBehavior.h"
#include "rust/sim/cp.h"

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
    case EE_UNITS_CG_ATTACK_IMPACT: EECgObject<EEComplexUnit>((int64_t)inUnit)->SetGoal(EEUGRust::NewAttackUnit(EECgObject<EEComplexUnit>((int64_t)inUnit), EECgObject<EEUnit>((int64_t)inA), false, false), 0, 0); return 0;
    case EE_UNITS_CG_IN_RANGE_TO_HIT: return EECombatWorld(EE_COMBAT_WORLD_IN_RANGE_TO_HIT, EECgObject<EEComplexUnit>((int64_t)inUnit), EECgObject<EEUnit>((int64_t)inA)) != 0;
    case EE_UNITS_CG_IN_REACH: return EECgObject<EEComplexUnit>((int64_t)inUnit)->IsInReach(EECgObject<EEUnit>((int64_t)inA));
    case EE_UNITS_CG_SEEN: return EECombatIsSeenBy(EECgObject<EEUnit>((int64_t)inA), EECgObject<EEComplexUnit>((int64_t)inUnit)->mPlayer, inB != 0);
    case EE_UNITS_CG_FACES: return EECgObject<EEComplexUnit>((int64_t)inUnit)->mUnitClass->FacesTarget(EECgObject<EEComplexUnit>((int64_t)inUnit), EECgObject<EEUnit>((int64_t)inA), inB != 0);
    case EE_UNITS_CG_DISTANCE_SQUARED: (*ioF)[0] = (float)(ee_cp_distance_squared_to_unit((uint64_t)(uintptr_t)static_cast<EEUnit*>((EECgObject<EEComplexUnit>((int64_t)inUnit))), (uint64_t)(uintptr_t)(EECgObject<EEUnit>((int64_t)inA)))); return 0;
    case EE_UNITS_CG_BORDERING: return ee_units_cu_small(EE_UNITS_CU_S_DO_IS_ON_TILE_BORDERING, (EECgObject<EEComplexUnit>((int64_t)inUnit)), (EECgObject<EEUnit>((int64_t)inA)), 0) != 0;
    case EE_UNITS_CG_GATE_CLOSED: return EECombatIsGateClosed(EECgObject<EEComplexUnit>((int64_t)inUnit), EECgObject<EEUGRust>((int64_t)inA));
    case EE_UNITS_CG_STILL_REACHABLE: return EECombatIsStillReachable(EECgObject<EEComplexUnit>((int64_t)inUnit), EECgObject<EEUGRust>((int64_t)inA));
    case EE_UNITS_CG_ENEMY_IN_RANGE: return EEIsEnemyWithinRange(EECgObject<EEComplexUnit>((int64_t)inUnit));
    case EE_UNITS_CG_MISSILE_CONDITION: return (uint32_t)EECgObject<EEUnitClass>((int64_t)inA)->MissileEvaluateCondition(EECgObject<EEComplexUnit>((int64_t)inUnit), (unsigned long)inB);
    case EE_UNITS_CG_CAN_REACH_TILE: return EECgObject<EEComplexUnit>((int64_t)inUnit)->CanReachTile((long)inB, (long)inC);
    case EE_UNITS_CG_FACES_POINT: return EECgObject<EEComplexUnit>((int64_t)inUnit)->GetUnitClass()->FacesPoint(EECgObject<EEComplexUnit>((int64_t)inUnit), EECgObject<EEUGRust>((int64_t)inA)->GetGroundTarget(), true);
    case EE_UNITS_CG_HEAL_IN_RANGE: return EECombatHealInRange(EECgObject<EEComplexUnit>((int64_t)inUnit), EECgObject<EEUnit>((int64_t)inA));
    case EE_UNITS_CG_REPAIRABLE: return EECgObject<EEComplexUnit>((int64_t)inA)->IsRepairable();
    case EE_UNITS_CG_FIND_IMPACT: return EEObj(((EEUnit*)(uintptr_t)ee_units_ucn_impact_unit((uint64_t)(uintptr_t)(EECgObject<EEComplexUnit>((int64_t)inUnit)))));
    case EE_UNITS_CG_GROUND_IMPACT: return EECgObject<EEUnitClass>((int64_t)inA)->CheckGroundImpact(EECgObject<EEComplexUnit>((int64_t)inUnit));
    case EE_UNITS_CG_WATER_IMPACT: return EECgObject<EEUnitClass>((int64_t)inA)->CheckWaterImpact(EECgObject<EEComplexUnit>((int64_t)inUnit));
    case EE_UNITS_CG_SET_TRANSFORMATION: EECgObject<EEComplexUnit>((int64_t)inUnit)->SetTransformation(*EECgObject<GETransformation>(inB), true); return 0;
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
    case EE_COMBAT_Q_IGNORED_COUNT: return (uint32_t)EEQueryComplex(inObject)->mIgnoredTargets.size();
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
    case EE_COMBAT_A_IGNORE: EEQueryContextOf(inContext)->mUnit->IgnoreTarget(EEQueryComplex(inObject)); break;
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
    case EE_COMBAT_W_IGN_TILE_X: return EEQueryComplex(inObject)->mIgnoredTargets[(size_t)(*ioArgs)[0]].mTileX;
    case EE_COMBAT_W_IGN_TILE_Y: return EEQueryComplex(inObject)->mIgnoredTargets[(size_t)(*ioArgs)[0]].mTileY;
    case EE_COMBAT_W_IGN_FROM_X: return EEQueryComplex(inObject)->mIgnoredTargets[(size_t)(*ioArgs)[0]].mFromX;
    case EE_COMBAT_W_IGN_FROM_Y: return EEQueryComplex(inObject)->mIgnoredTargets[(size_t)(*ioArgs)[0]].mFromY;
    case EE_COMBAT_W_IGN_UNIT_ID: return EEQueryComplex(inObject)->mIgnoredTargets[(size_t)(*ioArgs)[0]].mUnitID;
    case EE_COMBAT_W_IGN_TIME: return EEQueryComplex(inObject)->mIgnoredTargets[(size_t)(*ioArgs)[0]].mTime;
    case EE_COMBAT_W_IGN_ERASE_TO_END: EEQueryComplex(inObject)->mIgnoredTargets.erase(EEQueryComplex(inObject)->mIgnoredTargets.begin() + (size_t)(*ioArgs)[0], EEQueryComplex(inObject)->mIgnoredTargets.end()); return 0;
    case EE_COMBAT_W_IGN_ERASE_RANGE: EEQueryComplex(inObject)->mIgnoredTargets.erase(EEQueryComplex(inObject)->mIgnoredTargets.begin() + (size_t)(*ioArgs)[0], EEQueryComplex(inObject)->mIgnoredTargets.begin() + (size_t)(*ioArgs)[1]); return 0;
    case EE_COMBAT_W_IGN_PUSH_FRONT: EEQueryComplex(inObject)->mIgnoredTargets.push_front(EEComplexUnitAttacker()); return 0;
    case EE_COMBAT_W_IGN_SET_TILE_X: EEQueryComplex(inObject)->mIgnoredTargets[0].mTileX = (long)(*ioArgs)[0]; return 0;
    case EE_COMBAT_W_IGN_SET_TILE_Y: EEQueryComplex(inObject)->mIgnoredTargets[0].mTileY = (long)(*ioArgs)[0]; return 0;
    case EE_COMBAT_W_IGN_SET_FROM_X: EEQueryComplex(inObject)->mIgnoredTargets[0].mFromX = (long)(*ioArgs)[0]; return 0;
    case EE_COMBAT_W_IGN_SET_FROM_Y: EEQueryComplex(inObject)->mIgnoredTargets[0].mFromY = (long)(*ioArgs)[0]; return 0;
    case EE_COMBAT_W_IGN_SET_UNIT_ID: EEQueryComplex(inObject)->mIgnoredTargets[0].mUnitID = (unsigned long)(*ioArgs)[0]; return 0;
    case EE_COMBAT_W_IGN_SET_TIME: EEQueryComplex(inObject)->mIgnoredTargets[0].mTime = (unsigned long)(*ioArgs)[0]; return 0;
    case EE_COMBAT_W_IGNORED_TIME: EEQueryComplex(inObject)->mIgnoredTargets[(size_t)(*ioArgs)[0]].mTime = (unsigned long)(*ioArgs)[1]; return 0;
    // the reach tests' continent queries: Rust (world_views.rs reach_op)
    case EE_COMBAT_W_OTHER_CONTINENT: return EEQueryComplex(inObject)->IsOnOtherContinentThan(EEQueryComplex(inOther));
    case EE_COMBAT_W_AG_NEW_LOCATION: EEQueryContextOf(inContext)->mAttackedGoal = EEUGRust::NewLocation(EEQueryComplex(inOther)->mPhysicalModel.GetLocation().GetX(), EEQueryComplex(inOther)->mPhysicalModel.GetLocation().GetY(), 0.0f, false, false, false, 0.0f, false, 0); return 0;
    case EE_COMBAT_W_AG_NEW_ATTACK: EEQueryContextOf(inContext)->mAttackedGoal = EEUGRust::NewAttackUnit(EEQueryComplex(inObject), EEQueryComplex(inOther), false, false); return 0;
    case EE_COMBAT_W_AG_SET_GOAL: EEQueryComplex(inObject)->SetGoal(EEQueryContextOf(inContext)->mAttackedGoal, 1, 0); return 0;
    case EE_COMBAT_W_NEAR_LIST: return (uint64_t)(uintptr_t)&EEQueryContextOf(inContext)->mNear;
    case EE_COMBAT_W_NEAR_UNIT: return EEQueryHandleOf(EEQueryContextOf(inContext)->mNear[(size_t)(*ioArgs)[0]]);
    case EE_COMBAT_W_CAN_ATTACK_CLASS: return EEQueryComplex(inObject)->CanAttackClass(EEQueryUnit(inOther)->GetUnitClass());
    case EE_COMBAT_W_IS_IGNORED: return EEQueryComplex(inObject)->IsTargetIgnored(EEQueryComplex(inOther), true);
    case EE_COMBAT_W_HELP_CLONE: EEQueryContextOf(inContext)->mHelpGoal = EEQueryContextOf(inContext)->mAttackedGoal->Clone(); return 0;
    case EE_COMBAT_W_HELP_HAS_ACTION: return EEQueryComplex(inObject)->GetClass()->FindAction(EEQueryContextOf(inContext)->mHelpGoal->GetStartAction()) != NULL;
    case EE_COMBAT_W_HELP_SET_GOAL: EEQueryComplex(inObject)->SetGoal(EEQueryContextOf(inContext)->mHelpGoal, 1, 0); return 0;
    case EE_COMBAT_W_HELP_START_ACTION: EEQueryComplex(inObject)->StartAction(EEQueryContextOf(inContext)->mHelpGoal->GetStartAction()); return 0;
    case EE_COMBAT_W_DEREFERENCE_LAST_ATTACKER: EEQueryComplex(inObject)->mLastAttacker->Dereference(); return 0;
    case EE_COMBAT_W_SHOT_EFFECT_AT: gWorld.GetEffectManager()->CreateEffect(EEQueryComplex(inObject), static_cast<const GE3DPoint&>(EEQueryContextOf(inContext)->mPoint), EEQueryContextOf(inContext)->mClass->mShotEffect, NULL, 0); return 0;
    // damage.rs (R5b.2, tenth round): ApplyHit, ApplyAreaDamage, ComputeDamage
    case EE_COMBAT_W_DI_ATTACK_FACTOR: return UFloatBits(gToHitTable.GetAttackFactor((long)(*ioArgs)[0], EEQueryUnit(inOther)->mUnitClass, EEQueryComplex(inObject)->mPlayer->GetPlayerID(), EEQueryUnit(inOther)->mPlayer->GetPlayerID()));
    case EE_COMBAT_W_DI_WEAPON_FACTOR: return UFloatBits(gWeaponToHitFactors[EEQueryUnit(inOther)->mUnitClass->mWeapon][(*ioArgs)[0]]);
    case EE_COMBAT_W_RULE_FANATIC_FACTOR: return UFloatBits(EERuleFloat(EEGetRules().mCombat.mFanaticFactor));
    case EE_COMBAT_W_RULE_ELEVATION_STEP: return UFloatBits(EEGetRules().mCombat.mElevationStep);
    case EE_COMBAT_W_RULE_ALLY_FACTOR: return UFloatBits(EEGetRules().mCombat.mAllyFactor);
    case EE_COMBAT_W_RULE_HERD_ALLY_FACTOR: return UFloatBits(EEGetRules().mCombat.mHerdAllyFactor);
    case EE_COMBAT_W_RULE_TRAMPLE_THRESHOLD: return UFloatBits(EEGetRules().mCombat.mTrampleThreshold);
    case EE_COMBAT_W_RULE_DEAD_FOOD_SHARE: return UFloatBits(EEGetRules().mCombat.mDeadFoodShare);
    case EE_COMBAT_W_ELEVATION: return UFloatBits(EEQueryContextOf(inContext)->mClass->GetElevationFactor(EEQueryComplex(inObject), EEQueryComplex(inOther)));
    case EE_COMBAT_W_HC_SPECIAL_WEAPON: return (uint64_t)(uintptr_t)gUnitClassTable[kUnitTypeCapitalShipSpecialWeapon];
    case EE_COMBAT_W_HC_UPGRADE: return (uint64_t)(uintptr_t)EEQueryComplex(inObject)->mPlayer->GetUpgrade(EEObjectOf<EEUnitClass>((*ioArgs)[0])->mUnitType);
    case EE_COMBAT_W_HC_UPGRADE_ATTACK: return UFloatBits(EEObjectOf<EEUnitClassUpgrade>((*ioArgs)[0])->GetAttack());
    case EE_COMBAT_W_UE_CREATE: gWorld.mEffectManager->CreateUnitEffect(EEQueryComplex(inObject), EEQueryContextOf(inContext)->mEffect, NULL, false, 0, 0); return 0;
    case EE_COMBAT_W_TAKE_HIT: EEQueryUnit(inObject)->TakeHit(EEQueryComplex(inOther), (long)(*ioArgs)[0], EEQueryComplex(inOther)->mPlayer->GetPlayerID(), 1); return 0;
    case EE_COMBAT_W_UNIT_DAMAGED: EEQueryUnit(inObject)->mUnitClass->UnitDamaged(EEQueryUnit(inObject)->GetComplexUnit(), EEQueryComplex(inOther), (long)(*ioArgs)[0]); return 0;
    case EE_COMBAT_W_PATH_START_AT: EEQueryComplex(inObject)->GetPathStart(*EEObjectOf<GE3DPoint>((*ioArgs)[0]), *EEObjectOf<float>((*ioArgs)[1])); return 0;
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
