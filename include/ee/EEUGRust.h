// New (port; docs/RUST_PLAN.md R5b.4, rounds 16 to 22; R5b.2 for the attack and heal goals): EEUGRust, the class
// every goal class moved into, is since round 22 the goal class itself (ee/EEUnitGoal.h: no base class and no
// vtable left); the name stays for its callers. Here: the kind casts and the helpers of EEUGRust.cpp.
#ifndef EE_EEUGRUST_H
#define EE_EEUGRUST_H

#include <stdint.h>

#include "ee/EEUnitGoal.h"

struct EeUnitsGoalIo;

typedef EEUnitGoal EEUGRust;

// the goal of kind inKind (the old EEGoalCast<EEUGPatrol>, <EEUGCastCalamity>, <EEUGExplore>,
// <EEUGUnloadTransport>), NULL for another or none
inline EEUGRust* EERustGoalCast(EEUnitGoal* inGoal, unsigned char inKind) { return inGoal != NULL && inGoal->mKind == inKind ? static_cast<EEUGRust*>(inGoal) : NULL; }
// the attack-ground and attack-unit goals (the old EEGoalCast<EEUGAttackGround>, <EEUGAttackUnit>)
inline EEUGRust* EEAttackUnitCast(EEUnitGoal* inGoal) { return EERustGoalCast(inGoal, kGoalAttackUnit); }
// the location goal (the old EEGoalCast<EEUGLocation> and dynamic_cast to EEUGLocation once the heal goal no longer
// derived from it), NULL for another kind or none
inline EEUGRust* EELocationGoalCast(EEUnitGoal* inGoal) { return EERustGoalCast(inGoal, kGoalLocation); }
// the old dynamic_cast<EEUGLoadTransport*>, <EEUGLoadGarrison*> and <EEUGLoadContainer*> (either)
inline EEUGRust* EELoadTransportGoalCast(EEUnitGoal* inGoal) { return EERustGoalCast(inGoal, kGoalLoadTransport); }
inline EEUGRust* EELoadGarrisonGoalCast(EEUnitGoal* inGoal) { return EERustGoalCast(inGoal, kGoalLoadGarrison); }

#endif
