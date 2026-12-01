// New (port), TEST ONLY: the host of the two capture sweeps whose bodies are Rust (the units' lane, round 5): the
// units sweep of EE-SIM --unit-sweep (ee_sim units unit_sweep.rs, the capture's units profile) and the active
// groups' sweep (ag_sweep.rs, the groups profile, its AGPL records). The Rust reads the world through the views and
// writes the AGPL record (the world lane, round 2); each case here is one call the sweeps make: a unit made or
// produced, a group or goal made, a group's or unit's member call.
#include <windows.h>
#include <stdio.h>
#include <string.h>
#include <vector>

#include "lle/LowLevelEngine.h"

#include "ee/EEPlayer.h"
#include "ee/EEUnit.h"
#include "ee/EEWorld.h"
#include "ee/EEMap.h"
#include "ee/EEUGRust.h"
#include "ee/EEPhysics.h"
#include "ee/EEPhysicsModel.h"
#include "ee/EEFormation.h"
#include "ee/EETown.h"
#include "rust/sim/units.h"
#include "rust/sim/combat.h"
#include "rust/game/rts.h"

namespace {

template <class T> T* Of(uint64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }

}   // namespace

// ee_sim units unit_sweep.rs EE_UNITS_SWEEP_OP_* (the point: three floats a call reads or writes, the fourth a move's
// yaw)
extern "C" int64_t ee_units_sweep_host(int32_t inOp, uint64_t inA, uint64_t inB, int64_t inC, int64_t inD, float* ioPoint)
{
    GE3DPoint& thePoint = *reinterpret_cast<GE3DPoint*>(ioPoint);
    switch (inOp) {
    case EE_UNITS_SWEEP_OP_IS_BUILDING: return Of<EEUnitClass>(inA)->IsBuilding() ? 1 : 0;
    case EE_UNITS_SWEEP_OP_IS_LAND_BUILDING: return Of<EEUnitClass>(inA)->IsLandBuilding() ? 1 : 0;
    case EE_UNITS_SWEEP_OP_IS_AIRCRAFT: return Of<EEUnitClass>(inA)->IsAircraft() ? 1 : 0;
    case EE_UNITS_SWEEP_OP_MODEL_KIND: return Of<EEUnitClass>(inA)->mPhysicsModel != NULL ? Of<EEUnitClass>(inA)->mPhysicsModel->mKind : 0xff;
    case EE_UNITS_SWEEP_OP_CREATE_UNIT: return (int64_t)(uintptr_t)(EEUnit*)(uintptr_t)ee_units_uck_dispatch(EE_UNITS_BODY_CREATE_UNIT, (Of<EEUnitClass>(inA)), NULL, EEUnitClass::H(NULL), (int64_t)(uint32_t)((long)inC) | (int64_t)((uint64_t)(uint32_t)((long)inD) << 32), (int64_t)(Of<EEPlayer>(inB)->GetPlayerID()) * 2 + false, NULL);
    case EE_UNITS_SWEEP_OP_ADD_PENDING: Of<EEPlayer>(inA)->AddPendingUnits(false, true); return 0;
    case EE_UNITS_SWEEP_OP_FLUSH_PLACEMENTS: ee_rts_world_flush_queued_placements(&gWorld); return 0;
    case EE_UNITS_SWEEP_OP_SET_BUILT: ee_units_cu_body(EE_UNITS_CU_DO_SET_BUILT, (Of<EEUnit>(inA)->GetComplexUnit()), 1, 0, 1); return 0;
    case EE_UNITS_SWEEP_OP_PLACE_ON_GROUND: gWorld.mMap->PlaceUnitOnGround(Of<EEUnit>(inA)); return 0;
    case EE_UNITS_SWEEP_OP_PRODUCE_UNIT: return ee_units_uc_produce(Of<EEComplexUnit>(inA)->mUnitClass, Of<EEComplexUnit>(inA), Of<EEUnitClass>(inB), false) ? 1 : 0;
    case EE_UNITS_SWEEP_OP_NEW_ATTACK_ORDER: return (int64_t)(uintptr_t)ee_units_goal_new_call(2, true, EE_COMBAT_GOAL_NEW_ATTACK, inA, inB, 0, 0, 0);
    case EE_UNITS_SWEEP_OP_POSITION: Of<EEUnit>(inA)->GetPosition(thePoint); return 0;
    case EE_UNITS_SWEEP_OP_NEW_LOCATION_ORDER: return (int64_t)(uintptr_t)EEUnitGoal::NewLocation(&thePoint, false, true, false, 0.0f, false, 0);
    case EE_UNITS_SWEEP_OP_SET_GOAL: ee_units_unit_set_goal((uint64_t)(uintptr_t)Of<EEComplexUnit>(inA), (uint64_t)(uintptr_t)(Of<EEUnitGoal>(inB)), 0, (int32_t)0); return 0;
    case EE_UNITS_SWEEP_OP_GROUP_NEW: return (int64_t)(uintptr_t)EEActiveGroup::New(Of<EEPlayer>(inA));
    case EE_UNITS_SWEEP_OP_ADD_MEMBER: ee_units_group_do(Of<EEActiveGroup>(inA), true ? 13 : 14, Of<EEComplexUnit>(inB)); return 0;
    case EE_UNITS_SWEEP_OP_FORMATION_CREATE: return (int64_t)(uintptr_t)EEFormation::Create((long)inA);
    case EE_UNITS_SWEEP_OP_SET_FORMATION: ee_units_group_set_formation(static_cast<EEGroup*>(Of<EEActiveGroup>(inA)), Of<EEFormation>(inB)); return 0;
    case EE_UNITS_SWEEP_OP_FORMATION_DEREFERENCE: Of<EEFormation>(inA)->Dereference(); return 0;
    case EE_UNITS_SWEEP_OP_GROUP_SET_GOAL: ee_units_group_set_goal(Of<EEActiveGroup>(inA), Of<EEUnitGoal>(inB), inC != 0); return 0;
    case EE_UNITS_SWEEP_OP_ADD_PENDING_GROUP: ee_units_player_groups_push(Of<EEActiveGroup>(inA)->GetPlayer()->mGroupLists, EE_UNITS_PLAYER_GROUPS_PENDING, Of<EEActiveGroup>(inA)); return 0;
    case EE_UNITS_SWEEP_OP_PLAN: ee_units_ag_plan((uint64_t)(uintptr_t)Of<EEActiveGroup>(inA)); return 0;
    case EE_UNITS_SWEEP_OP_TOWN_PATROL: return (int64_t)(uintptr_t)Of<EETown>(inA)->mPatrolGroup;
    case EE_UNITS_SWEEP_OP_RANDOM: return gPhysics->GetRandom(0L, 0x3fffffffL);
    case EE_UNITS_SWEEP_OP_GOAL_LOCATION: ee_units_goal_point(EE_UNITS_GOAL_LOCATION, Of<EEUnitGoal>(inA), 0, (float(*)[3])&thePoint.mX, true); return 0;
    case EE_UNITS_SWEEP_OP_GROUP_MOVEMENT: ee_units_location_goal_set_group(inA, 0, inB != 0); return 0;
    case EE_UNITS_SWEEP_OP_PENDING_GROUPS: return (int64_t)ee_units_player_groups_len(Of<EEPlayer>(inA)->mGroupLists, EE_UNITS_PLAYER_GROUPS_PENDING);
    case EE_UNITS_SWEEP_OP_TELL: ee_units_group_tell(Of<EEActiveGroup>(inA), Of<EEComplexUnit>(inB), (const float(*)[3])&thePoint.mX); return 0;
    // the goals (ag_sweep.rs EE_UNITS_SWEEP_GOAL_*): unit a, target b (a unit or a patrol group), the point
    case EE_UNITS_SWEEP_OP_GOAL_MOVE: return (int64_t)(uintptr_t)EEUGRust::NewLocation(&thePoint, true, true, ioPoint[3] != 0.0f, ioPoint[3], false, 0);
    case EE_UNITS_SWEEP_OP_GOAL_ATTACK_UNIT: return (int64_t)(uintptr_t)ee_units_goal_new_call(2, true, EE_COMBAT_GOAL_NEW_ATTACK, inA, inB, 0, 0, 0);
    case EE_UNITS_SWEEP_OP_GOAL_ATTACK_GROUND: return (int64_t)(uintptr_t)ee_units_goal_new_point(kGoalAttackGround, true, EE_COMBAT_GOAL_NEW_GROUND, thePoint.GetX(), thePoint.GetY(), thePoint.GetZ());
    case EE_UNITS_SWEEP_OP_GOAL_GATHER: return (int64_t)(uintptr_t)EEUGRust::NewGather(Of<EEUnit>(inA), Of<EEUnit>(inB), true);
    case EE_UNITS_SWEEP_OP_GOAL_HEAL: return (int64_t)(uintptr_t)EEUGRust::New(15, true, EE_COMBAT_GOAL_NEW_HEAL, inA);
    case EE_UNITS_SWEEP_OP_GOAL_EXPLORE: return (int64_t)(uintptr_t)EEUGRust::New(10, true, EE_UNITS_GOAL_NEW_EXPLORE);
    case EE_UNITS_SWEEP_OP_GOAL_UNLOAD: return (int64_t)(uintptr_t)ee_units_goal_new_call(8, true, EE_UNITS_GOAL_NEW_UNLOAD, inA, 0, (long)thePoint.mX, (long)thePoint.mY, 0);
    case EE_UNITS_SWEEP_OP_GOAL_PATROL: return (int64_t)(uintptr_t)EEUGRust::New(9, true, EE_UNITS_GOAL_NEW_PATROL, inB, EEUnitGoal::H(static_cast<EEComplexUnit*>(ee_units_pg_last(Of<EEPPatrolGroup>(inB)))));
    default: return 0;
    }
}
