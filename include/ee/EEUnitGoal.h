// EEUnitGoal.h (RECONSTRUCTION; file name inferred). What a unit is doing (RTTI EEUnitGoal; vtable 0x43cc64)
// Layout of the original: EEUGAttackGround sizeof 0x2c = its new-site size, ctor 0x23c589 exact in EEUnitGoal.cpp;
// EEUGGather sizeof 0x44, ctor 0x23c63f; EEUGCastCalamity sizeof 0x34, ctor 0x2209c9; EEUGAttackUnit sizeof 0x44,
// ctor 0x23c5b2; EEUGHealUnit sizeof 0x40, ctor 0x2252d0. Member names are provisional.
//
// New (port; docs/RUST_PLAN.md R5b.4, rounds 16 to 22; R5b.2 for the attack and heal goals): every goal class moved
// whole into Rust, so the base class and the one class left (EEUGRust, now a second name of this one: ee/EEUGRust.h)
// are one class with no vtable. The object is the goal the queues, the unit's mGoalState and the save hold: its base
// fields here, its own state and every body Rust's (rust/crates/ee_sim/src/units/rust_goal.rs dispatches by mKind:
// location.rs, patrol.rs, calamity.rs, explore.rs, unload.rs, load.rs, build.rs, gather.rs; the attack and heal
// kinds go to ee_combat's goal dispatch: goal_objects.rs, goal_attack.rs, goal_heal.rs). The base goal's own bodies
// (EEUnitGoal.cpp 0x23c332..0x23c83a: GetDestination, Start, EvaluateCondition, the base record's Save and Load,
// the trivial slots) are the dispatch's defaults; CreateGoal and the constructor are EEUGRust.cpp's. The goal classes
// it replaces: EEUGLocation (0x227621..0x227de8), EEUGPatrol (0x227de8..0x2283bc; EEPlayer's SetPatrolGroup 0x563659
// with it), EEUGCastCalamity (0x220986..0x2213dd), EEUGExplore (0x2213dd..0x221d98), EEUGUnloadTransport
// (0x2283bc..0x228c4c), EEUGLoadContainer (0x22585a..0x226a43), EEUGLoadGarrison (0x226a43..0x2271c7),
// EEUGLoadTransport (0x2271c7..0x227621), EEUGBuildRepair (0x21e0c1..0x220986), EEUGGather (0x221d98..0x22528d),
// EEUGAttackGround (0x21ce6c..0x21d2f4), EEUGAttackUnit (0x21d2f4..0x21e0c1), EEUGHealUnit (0x22528d..0x22585a).
#ifndef EE_EEUNITGOAL_H
#define EE_EEUNITGOAL_H

#include <stdio.h>                      // FILE (the out-of-synch dumps)
#include <stdint.h>
#include <vector>

#include "lle/U2DPoint.h"
#include "rust/sim/records.h"
#include "rust/sim/unit_ids.h"        // kGoalAttackGround

class EEComplexUnit;
class EEPlayer;
class EEUnit;
typedef struct EeUnitsPatrolGroup EEPPatrolGroup;
class FSFile;
class GE2DPoint;
class GE3DPoint;
class UWideString;
struct EeUnitsGoalIo;

class EEUnitGoal : public EeUnitsGoalBase {
public:
    // New (units behaviour, round 3): a goal is a Rust object (ee_units goal_obj.rs) whose head is these members:
    // made by Make (0x23c375: active, idle, kind inKind, the next goal id, stamped with the game time; its own state
    // not made yet: the New functions below make it), deleted by delete (the destructor runs the kind's destroy, the
    // memory is Rust's). The bodies that write no file or text are one ee_units_goal_call each.
    static void* operator new(size_t) = delete;
    static void operator delete(void* inGoal);
    ~EEUnitGoal();

    // two of the original's virtuals (vtable 0x43cc64: +0x14, +0x1c) that write a file or a text
    void DumpOutOfSynch(FILE* inFile);
    void GetDebugLine(UWideString& ioText);

    // one body of the goal with the registered world host (ee_units goal_obj.rs), an object's handle
    int64_t Call(int32_t inOperation, uint64_t inA = 0, uint64_t inB = 0, EeUnitsGoalIo* ioArgs = NULL) const;
    const EeUnitsGoalBase* Base() const { return reinterpret_cast<const EeUnitsGoalBase*>(this); }
    static uint64_t H(const void* inObject) { return (uint64_t)(uintptr_t)inObject; }
    // the object of a handle a body answers
    template <class T> static T* Of(int64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }
    // a new goal of a kind made by its body's operation (the New functions)
    static EEUnitGoal* New(unsigned char inKind, bool inArg, int32_t inOperation, uint64_t inA = 0, uint64_t inB = 0,
                           EeUnitsGoalIo* ioArgs = NULL);
    // one field of a body's answer block
    int64_t Field(int32_t inOperation, int inIndex) const;

    // a location goal (kGoalLocation; ee_units location.rs; EEUGLocation's constructors): at the point (x, y, z; a
    // map position at height 0; a 3D point) with the forced-move, facing (its yaw), auto-waypoint flags and the group
    // path state. None uses group movement.
    static EEUnitGoal* NewLocation(float inX, float inY, float inZ, bool inArg, bool inIsForcedMove, bool inShouldFace,
                                   float inYaw, bool inIsAutoWaypoint, unsigned char inGroupPathState);
    static EEUnitGoal* NewLocation(const GE2DPoint& inLocation, bool inArg, bool inIsForcedMove, bool inShouldFace,
                                   float inYaw, bool inIsAutoWaypoint, unsigned char inGroupPathState)
    {
        return NewLocation(inLocation.GetX(), inLocation.GetY(), 0.0f, inArg, inIsForcedMove, inShouldFace, inYaw,
                           inIsAutoWaypoint, inGroupPathState);
    }
    static EEUnitGoal* NewLocation(const GE3DPoint* inLocation, bool inArg, bool inIsForcedMove, bool inShouldFace,
                                   float inYaw, bool inIsAutoWaypoint, unsigned char inGroupPathState)
    {
        return NewLocation(inLocation->GetX(), inLocation->GetY(), inLocation->GetZ(), inArg, inIsForcedMove, inShouldFace,
                           inYaw, inIsAutoWaypoint, inGroupPathState);
    }
    // the location goal's point (the record's, no host call)
    GE3DPoint GetLocation() const;
    void SetLocation(const GE3DPoint& inLocation);

    // an attack on a unit's target (kGoalAttackUnit; ee_combat goal_objects.rs)
    EEUnit* GetAttackTarget() const;
    // a load goal (kGoalLoadTransport, kGoalLoadGarrison): the container and the units, all referenced; inUnits is
    // sorted by id and loses its duplicates, as the original constructors did to the caller's list
    static EEUnitGoal* NewLoad(unsigned char inKind, EEComplexUnit* inContainer, std::vector<EEComplexUnit*>& inUnits,
                               bool inArg);
    // a gather goal (kGoalGather): the resource and the storage, both referenced (EEUGGather(inResource, inStorage,
    // inArg)); its resource
    static EEUnitGoal* NewGather(EEUnit* inResource, EEUnit* inStorage, bool inArg);
    EEUnit* GetGatherResource();

    // the members (mIsActive +0x04 of the original, mKind, mAction, mStartTime, mCreationTime, mID, mPathAttempts,
    // mB1C, mB1D): the Rust record EeUnitsGoalBase, the base above (ee_sim units goal_obj.rs)
};

// EEUnitGoal::mKind's kinds: Rust's enum (ee_sim unit_ids.rs, rust/sim/unit_ids.h).

#endif
