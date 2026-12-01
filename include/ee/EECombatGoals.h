// New (port): the attack, attack-ground and heal goals' trigger tests and steps, and the shots' trigger tests, as
// plain records (docs/RUST_PLAN.md R5b.2, sixth round; rust/crates/ee_sim/src/combat/goals.rs). The C++ fills the plain
// reads of a test (EeCombatConditionIn, null-safe) or a step (EeCombatStepIn); the lazy reads and the step's
// operations are logged into the record in the order they are made.
//
// With EE_SIM_CAPTURE set (ee/EESimCapture.h, tools/sim_capture.py) every test is folded into a CBTC record (some ten
// million tests a calamity game: one record per 4096 tests, their count and the FNV-1a 64 of each test's record and
// EeCombatConditionOut in order, the last batch at the game's end; EE_SIM_CAPTURE_CBTC_FULL=1 writes every test's
// bytes instead, for finding where two builds part) and every step appends a CBGS record (the record with its
// operations). A test that calls another captured test (the torpedo's other triggers, a base class's test) records
// both, the inner one first. The golden lines were recorded from the original C++ bodies (instrumented in place)
// before Rust took them.
#ifndef EE_EECOMBATGOALS_H
#define EE_EECOMBATGOALS_H

#include <stdint.h>
#include <string.h>

#include "rust/sim/combat.h"

class EEComplexUnit;
class EEUnit;
class EEUnitGoal;
class EEUnitClass;
class EEPlayer;
class GE3DPoint;

// an object's handle for the Rust (a complex unit's EEUnit base is at its address: its first base)
inline uint64_t EECombatObj(const void* inObject) { return (uint64_t)(uintptr_t)inObject; }

// The step of inGoal (inKind) through ee_combat_goal_step: the plan's operations executed on inUnit and inGoal as
// they are issued, then the CBGS record
inline void EECombatStep(int32_t inKind, EEComplexUnit* inUnit, EEUnitGoal* inGoal, EEUnit* inTarget)
    { ee_units_cg_step(inKind, EECombatObj(inUnit), EECombatObj(inGoal), EECombatObj(inTarget)); }

// CBXR (TEST ONLY): one call of the eighth round's reads (R5b.2), its outcome: the function, the unit's and target's
// ids (0 without one), the result and what the call left behind (per function below); folded like CBQR
// (EE_SIM_CAPTURE_CBXR_FULL=1 writes every call). Every call records (none of them calls another).
// (the function codes: ee_sim combat cg_query.rs, rust/sim/combat.h)
// IsTargetIgnored's and IgnoreTarget's record: the list's size and FNV-1a 32 (each entry's six fields in order)
inline void EECombatCaptureIgnored(uint32_t inFunc, const EEComplexUnit* inUnit, const EEComplexUnit* inTarget, int32_t inResult,
                                   uint32_t inCheckLocation)
    { ee_units_cgq_capture_ignored(inFunc, EECombatObj(inUnit), EECombatObj(inTarget), inResult, inCheckLocation); }
// A body of ee_combat world.rs (EE_COMBAT_WORLD_*: IsTargetIgnored, IgnoreTarget, CanReachUnit,
// IsOnTileBorderingTarget, EEIsAttackReachable, Attacked, FireShot) of inUnit on inTarget over the world host
// (ee_sim combat cg_context.rs); inClass the class of Attacked or FireShot (`this`), ioX, ioY EEIsAttackReachable's tile (written
// when the body sets it). Returns the body's answer (0/1).
inline int32_t EECombatWorld(int32_t inFunction, EEComplexUnit* inUnit, EEUnit* inTarget, EEUnitClass* inClass = NULL,
                             long* ioX = NULL, long* ioY = NULL)
    { return ee_units_cgq_world(inFunction, EECombatObj(inUnit), EECombatObj(inTarget), EECombatObj(inClass), ioX, ioY); }
// EEFindDropLocation (ee_combat leaves.rs find_drop_location) over the world host: the target out (NULL: none), the
// point in outLocation.
inline EEUnit* EECombatFindDropLocation(EEComplexUnit* inUnit, EEUnit* inTarget, GE3DPoint& outLocation)
    { return (EEUnit*)(uintptr_t)ee_units_cgq_find_drop_location(EECombatObj(inUnit), EECombatObj(inTarget), (float(*)[3])&outLocation); }
// EEGetHitDistanceSquared (ee_combat leaves.rs hit_distance_squared) over the world host.
inline float EECombatHitDistanceSquared(EEComplexUnit* inUnit, EEUnit* inTarget, float inX, float inY)
    { return ee_units_cgq_hit_distance_squared(EECombatObj(inUnit), EECombatObj(inTarget), inX, inY); }
// EEIsSeenBy (ee_combat leaves.rs is_seen_by) over the world host.
inline bool EECombatIsSeenBy(EEUnit* inUnit, EEPlayer* inPlayer, bool inExplored)
    { return ee_units_cgq_is_seen_by(EECombatObj(inUnit), EECombatObj(inPlayer), inExplored); }
// The damage of one hit (ee_combat damage.rs compute_damage; ee/EERules.h EEDamageForm, combat.yaml's constants):
// inUnit hits inTarget with inAttack, attack kind inAmmo (dbfamily column) and weapon inWeapon (dbweapontohit row);
// the elevation rule is inUnit's class's. inFriendlyFactor: splash on the own player's units. False when the hit does
// not get through (outAmount untouched), else outAmount. The trample's (EEPhysicsModel); ApplyHit and the splash are
// damage.rs's.
bool EECombatComputeDamage(int inForm, EEComplexUnit* inUnit, EEUnit* inTarget, float inAttack, long inAmmo, long inWeapon,
                           float inFriendlyFactor, long& outAmount);

#endif
