// New (port; docs/RUST_PLAN.md R5b.4, rounds 16 to 22; R5b.2 for the attack and heal goals): EEUGRust, the class
// every goal class moved into, is since round 22 the goal class itself (ee/EEUnitGoal.h: no base class and no
// vtable left); the name stays for its callers. Here: the kind casts and the helpers of EEUGRust.cpp.
#ifndef EE_EEUGRUST_H
#define EE_EEUGRUST_H

#include "ee/EEUnitGoal.h"

typedef EEUnitGoal EEUGRust;

#endif
