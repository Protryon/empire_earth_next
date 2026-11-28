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
struct EeUnitsLocationGoal;                 // rust/sim/units.h (Location)
struct EeCombatAttackGoal;                  // rust/sim/combat.h (Attack)

class EEUnitGoal : public EeUnitsGoalBase {
public:
    // New (units behaviour, round 3): a goal is a Rust object (ee_units goal_obj.rs) whose head is these members:
    // made by Make (0x23c375: active, idle, kind inKind, the next goal id, stamped with the game time; its own state
    // not made yet: the New functions below make it), deleted by delete (the destructor runs the kind's destroy, the
    // memory is Rust's). The bodies that write no file or text are one ee_units_goal_call each.
    static void* operator new(size_t) = delete;
    static void operator delete(void* inGoal);
    ~EEUnitGoal();

    // the original's virtuals (vtable 0x43cc64, by slot), each one call of the kind's body
    void AddCreatedUnit(EEComplexUnit* inUnit);   // +0x04
    void GetDestination(EEComplexUnit* inUnit, GE3DPoint& outLocation);
    // +0x0c (the gather goal reports 5000 while not active)
    bool IsActive(unsigned long* outValue);   // goal_calls.rs
    EEUnitGoal* Clone();  // +0x10
    void DumpOutOfSynch(FILE* inFile);                         // +0x14
    long GetOutOfSynchChecksum();   // +0x18
    void GetDebugLine(UWideString& ioText);                    // +0x1c
    // +0x24 (kGoalLoadTransport, kGoalLoadGarrison)
    bool IsLoadGoal() { return this->mKind == 7 || this->mKind == 12; }
    void GetGoalLocation(GE3DPoint& outLocation);
    long GetStartAction();            // +0x30
    unsigned long GetCreationTime() { return this->mCreationTime; }   // +0x38
    void SetOwner(EEComplexUnit* inUnit);   // +0x3c
    void Step(EEComplexUnit* inUnit);            // +0x40
    void Abandon(EEComplexUnit* inUnit);        // +0x4c
    long RepairPointers(unsigned long inMajorVersion, unsigned long inMinorVersion);  // +0x50
    void Start(EEComplexUnit* inUnit);          // +0x54
    // +0x5c: the base goal's count, then the kind's (the attack unit's: 0 also clears the sidestep count)
    void SetStartTime(long inValue) { this->mStartTime = inValue; }   // +0x60
    bool EvaluateCondition(EEComplexUnit* inUnit, unsigned long inEvent);  // +0x64
    void ReplaceUnit(EEComplexUnit* inOld, EEComplexUnit* inNew, EEComplexUnit* inUnit);  // +0x6c
    bool Suits(EEUnit* inUnit);    // +0x70
    void Work(EEComplexUnit* inUnit);           // +0x74

    // one body of the goal with the registered world host (ee_units goal_obj.rs), an object's handle
    int64_t Call(int32_t inOperation, uint64_t inA = 0, uint64_t inB = 0, EeUnitsGoalIo* ioArgs = NULL) const;
    // the same with an answer block of three integers (the bodies' {{x, y, z}} blocks: ee_units goal_calls.rs)
    int64_t Call3(int32_t inOperation, uint64_t inA, uint64_t inB, int64_t inI0, int64_t inI1 = 0, int64_t inI2 = 0) const;
    const EeUnitsGoalBase* Base() const { return reinterpret_cast<const EeUnitsGoalBase*>(this); }
    static uint64_t H(const void* inObject) { return (uint64_t)(uintptr_t)inObject; }
    // a Rust point (ee_base math types.rs Ge3DPoint) as a GE3DPoint
    static GE3DPoint PointOf(const EeGe3DPoint& inPoint) { return GE3DPoint(inPoint.mX, inPoint.mY, inPoint.mZ); }
    // the object of a handle a body answers
    template <class T> static T* Of(int64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }
    // a new goal of a kind made by its body's operation (the New functions)
    static EEUnitGoal* New(unsigned char inKind, bool inArg, int32_t inOperation, uint64_t inA = 0, uint64_t inB = 0,
                           EeUnitsGoalIo* ioArgs = NULL);
    // one field of a body's answer block
    int64_t Field(int32_t inOperation, int inIndex) const;
    EeUnitsLocationGoal Location() const;
    EeCombatAttackGoal Attack() const;

    // the copies pass it through a byte temporary, the other bools straight (provisional name)
    bool GetB1C() const { return this->mB1C; }
    unsigned char GetKind() const { return this->mKind; }

    // a location goal (kGoalLocation; ee_units location.rs; the four EEUGLocation constructors): at the point (x, y, z;
    // a map position at height 0; a 3D point) with the forced-move, facing (its yaw), auto-waypoint flags and the
    // group path state; or the load's empty goal (at 0, 0, 0, yaw 0, no facing). None uses group movement.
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
    static EEUnitGoal* NewLocation(bool inArg, bool inIsForcedMove, bool inIsAutoWaypoint, unsigned char inGroupPathState)
    {
        return NewLocation(0.0f, 0.0f, 0.0f, inArg, inIsForcedMove, false, 0.0f, inIsAutoWaypoint, inGroupPathState);
    }
    // the location goal's members (EEUGLocation's accessors; the record's fields, no host call): its point, the yaw
    // to face, the flags and the group path state
    GE3DPoint GetLocation() const;
    void SetLocation(const GE3DPoint& inLocation);
    bool GetIsForcedMove() const;
    bool GetIsAutoWaypoint() const;
    void SetUseGroupMovement(bool inValue);
    unsigned char GetGroupPathState() const;
    void SetGroupPathState(unsigned char inValue);
    // whether inUnit faces the goal's yaw (within a degree); if so it is turned to it exactly (EEUGLocation::FaceYaw)
    bool FaceYaw(EEComplexUnit* inUnit);

    // a patrol (kGoalPatrol): a new empty patrol group, no point (EEUGPatrol(inArg)); or an existing group and the
    // point to start at, both referenced (EEUGPatrol(inGroup, inTarget, inArg))
    static EEUnitGoal* NewPatrol(bool inArg);
    static EEUnitGoal* NewPatrol(EEPPatrolGroup* inGroup, EEComplexUnit* inTarget, bool inArg);
    // the patrol's group, its current point, the group moved to inGroup (the references moved)
    EEPPatrolGroup* GetPatrolGroup();
    EEComplexUnit* GetPatrolTarget();
    void SetPatrolGroup(EEPPatrolGroup* inGroup);

    // a cast (kGoalCastCalamity): the source casts the calamity of technology inCalamityType on the target unit or
    // at the tile, both units referenced (EEUGCastCalamity(...)); or the load's empty goal (EEUGCastCalamity(inArg))
    static EEUnitGoal* NewCastCalamity(EEComplexUnit* inSource, EEUnit* inTarget, long inTileX, long inTileY,
                                       long inCalamityType, bool inArg);
    static EEUnitGoal* NewCastCalamity(bool inArg);
    // the cast's technology (its tile and target unit when asked); where the calamity goes (the target, the source
    // for two technologies, else the tile; at the flying source's height)
    long GetCalamityType(long* outTileX = NULL, long* outTileY = NULL, EEUnit** outTarget = NULL);
    void GetCalamityTargetLocation(GE3DPoint& outLocation);

    // an explore goal (kGoalExplore): no tile searched yet (EEUGExplore(inArg)); the tile being explored's centre
    // (x and y only: EEUGExplore's GetTileCenter), the tile set
    static EEUnitGoal* NewExplore(bool inArg);
    void GetExploreTileCenter(GE3DPoint& outLocation);

    // an unload (kGoalUnloadTransport): the transport (referenced) unloads at the tile, its unload tiles found when
    // it carries cargo (EEUGUnloadTransport(...)); or the load's empty goal (EEUGUnloadTransport(inArg))
    static EEUnitGoal* NewUnloadTransport(EEComplexUnit* inTransport, long inX, long inY, bool inArg);
    static EEUnitGoal* NewUnloadTransport(bool inArg);
    // the transport (its unload tile when asked); another transport (the reference moved, its range taken); whether
    // the transport can unload at the tile (its class's test, else a free tile)
    EEComplexUnit* GetUnloadTransport(long* outX = NULL, long* outY = NULL);
    void SetUnloadTransport(EEComplexUnit* inTransport);
    bool CanUnloadAtDestination();

    // the combat lane's goals (ee_combat goal_objects.rs, goal_attack.rs; EEUGRust.cpp's GoalOp): an attack on the
    // ground at inTarget (kGoalAttackGround; EEUGAttackGround(inTarget, inArg), the load's at 0, 0, 0) and its point
    static EEUnitGoal* NewAttackGround(const GE3DPoint& inTarget, bool inArg);
    GE3DPoint GetGroundTarget();
    // an attack on a unit (kGoalAttackUnit; EEUGAttackUnit(inAttacker, inTarget, inArg3, inIsConvert): a multi-part
    // target's attack part, the target referenced, the attack counts; the load's EEUGAttackUnit(inArg) empty), its
    // target, attacker, last known target tile, convert flag, destination and sidestep count
    static EEUnitGoal* NewAttackUnit(EEComplexUnit* inAttacker, EEUnit* inTarget, bool inArg3, bool inIsConvert);
    EEUnit* GetAttackTarget() const;
    EEComplexUnit* GetAttacker() const;
    void SetAttacker(EEComplexUnit* inAttacker);
    // the old SetTarget (the reference moved, the tile)
    void SetAttackTarget(EEUnit* inTarget);
    // a gate target becomes the part EEGetAttackPart gives
    void RetargetGatePart(EEComplexUnit*);
    long GetAttackTileX() const;
    long GetAttackTileY() const;
    bool IsConvertAttack() const;
    unsigned long GetSidestepCount() const;
    void SetSidestepCount(unsigned long inCount);
    // a heal (kGoalHealUnit; EEUGHealUnit(inTarget, inArg): the location goal at the healee's position, the healee
    // referenced; the load's EEUGHealUnit(inArg): no healee, at 0, 0, 0), its healee, and the location it was made at
    // (the heal goal derived from EEUGLocation until it moved: ee_units_goal_location_point_any reads it)
    static EEUnitGoal* NewHealUnit(EEComplexUnit* inTarget, bool inArg);
    static EEUnitGoal* NewHealUnit(bool inArg);
    EEComplexUnit* GetHealTarget() const;
    // a load goal (kGoalLoadTransport, kGoalLoadGarrison): the container and the units, all referenced; inUnits is
    // sorted by id and loses its duplicates, as the original constructors did to the caller's list
    // (EEUGLoadTransport/EEUGLoadGarrison(inContainer, inUnits, inArg)); or the load's empty goal
    static EEUnitGoal* NewLoad(unsigned char inKind, EEComplexUnit* inContainer, std::vector<EEComplexUnit*>& inUnits,
                               bool inArg);
    static EEUnitGoal* NewLoad(unsigned char inKind, bool inArg);
    // the container, its and the units' rendezvous tiles, the garrison's valid flag (a building it can upgrade or a
    // capitol); the units to load (each added unless listed)
    EEComplexUnit* GetLoadContainer();
    U2DPoint<long> GetLoadContainerTile();
    U2DPoint<long> GetLoadUnitTile();
    bool IsLoadGarrisonValid();
    unsigned long GetNumLoadUnits();
    bool HasLoadUnit(EEComplexUnit* inUnit);
    void AddLoadUnit(EEComplexUnit* inUnit);
    void AddLoadUnits(const std::vector<EEComplexUnit*>& inUnits);   // goal_calls.rs

    // a build/repair goal (kGoalBuildRepair): the player's goal on the building's first part, referenced
    // (EEUGBuildRepair(inPlayer, inTarget, inArg)); or the load's empty goal (EEUGBuildRepair(inArg))
    static EEUnitGoal* NewBuildRepair(EEPlayer* inPlayer, EEUnit* inTarget, bool inArg);
    static EEUnitGoal* NewBuildRepair(bool inArg);
    // the building (NULL once dropped), its class's type, technology, tech tree node and class as the goal took
    // them; whether units other than the building block its footprint
    EEUnit* GetBuildTarget();
    long GetBuildTechTreeID();

    // a gather goal (kGoalGather): the resource and the storage, both referenced (EEUGGather(inResource, inStorage,
    // inArg)); or the load's empty goal (EEUGGather(inArg))
    static EEUnitGoal* NewGather(EEUnit* inResource, EEUnit* inStorage, bool inArg);
    static EEUnitGoal* NewGather(bool inArg);
    // the resource, the storage, the gathering and waiting flags, the destination; a new resource or storage (the
    // references moved)
    EEUnit* GetGatherResource();
    EEUnit* GetGatherStorage();
    // a waiting area by the resource (true when found); an unfinished living settlement within twice the
    // gatherer's line of sight (NULL if none)
    bool FindGatherSpot(EEComplexUnit* inUnit);

    // the members (mIsActive +0x04 of the original, mKind, mAction, mStartTime (saved from minor version 0x9d),
    // mCreationTime (from 0xa4), mID the goal's number (from 0x64), mPathAttempts, mB1C (from 0xf), mB1D (from 0x87)):
    // the Rust record EeUnitsGoalBase, the base above (ee_sim units goal_obj.rs)
};

// EEUnitGoal::mKind's kinds: Rust's enum (ee_sim unit_ids.rs, rust/sim/unit_ids.h).

#endif
