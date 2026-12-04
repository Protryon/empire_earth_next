// EEUnitGoal.h: EEUnitGoal (Rust-owned goal object headed by EeUnitsGoalBase).
#ifndef EE_EEUNITGOAL_H
#define EE_EEUNITGOAL_H

#include <stdio.h>
#include <stdint.h>
#include <vector>

#include "lle/U2DPoint.h"
#include "rust/sim/records.h"
#include "rust/sim/unit_ids.h"

class EEUnit;
typedef struct EeUnitsPatrolGroup EEPPatrolGroup;
class UWideString;
struct EeUnitsGoalIo;

extern "C" void ee_units_goal_dealloc(EeUnitsGoalBase* goal);
extern "C" int64_t ee_units_goal_call(int32_t op, const EeUnitsGoalBase* goal, uint64_t a, uint64_t b, EeUnitsGoalIo* io);
extern "C" void ee_gamecpp_goal_dump(const EeUnitsGoalBase* goal, void* file);
extern "C" void ee_gamecpp_goal_debug_line(const EeUnitsGoalBase* goal, void* text);
extern "C" void* ee_gamecpp_goal_attack_target(const EeUnitsGoalBase* goal);

class EEUnitGoal : public EeUnitsGoalBase {
public:
    static void* operator new(size_t) = delete;
    static void operator delete(void* inGoal) { ee_units_goal_dealloc(static_cast<EeUnitsGoalBase*>(inGoal)); }
    ~EEUnitGoal() { this->Call(1); }

    void DumpOutOfSynch(FILE* inFile) { ee_gamecpp_goal_dump(this->Base(), inFile); }
    void GetDebugLine(UWideString& ioText) { ee_gamecpp_goal_debug_line(this->Base(), &ioText); }

    int64_t Call(int32_t inOperation, uint64_t inA = 0, uint64_t inB = 0, EeUnitsGoalIo* ioArgs = NULL) const { return ee_units_goal_call(inOperation, this->Base(), inA, inB, ioArgs); }
    const EeUnitsGoalBase* Base() const { return reinterpret_cast<const EeUnitsGoalBase*>(this); }
    static uint64_t H(const void* inObject) { return (uint64_t)(uintptr_t)inObject; }
    template <class T> static T* Of(int64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }
    EEUnit* GetAttackTarget() const { return static_cast<EEUnit*>(ee_gamecpp_goal_attack_target(this->Base())); }
};

#endif
