// EEUnitGoal.h: EEUnitGoal (Rust-owned goal object headed by EeUnitsGoalBase).
#ifndef EE_EEUNITGOAL_H
#define EE_EEUNITGOAL_H

#include "rust/sim/records.h"

class EEUnitGoal : public EeUnitsGoalBase {
public:
    static void* operator new(size_t) = delete;
};

#endif
