// EECombatGoals.h
#ifndef EE_EECOMBATGOALS_H
#define EE_EECOMBATGOALS_H
#include <stdint.h>

#include "rust/sim/combat.h"

class EEComplexUnit;
class EEUnit;
class EEPlayer;
class GE3DPoint;

inline uint64_t EECombatObj(const void* inObject) { return (uint64_t)(uintptr_t)inObject; }

inline EEUnit* EECombatFindDropLocation(EEComplexUnit* inUnit, EEUnit* inTarget, GE3DPoint& outLocation)
    { return (EEUnit*)(uintptr_t)ee_units_cgq_find_drop_location(EECombatObj(inUnit), EECombatObj(inTarget), (float(*)[3])&outLocation); }
inline bool EECombatIsSeenBy(EEUnit* inUnit, EEPlayer* inPlayer, bool inExplored)
    { return ee_units_cgq_is_seen_by(EECombatObj(inUnit), EECombatObj(inPlayer), inExplored); }
#endif
