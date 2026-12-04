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

class EEUnitGoal : public EeUnitsGoalBase {
public:
    static void* operator new(size_t) = delete;
    static void operator delete(void* inGoal);
    ~EEUnitGoal();

    void DumpOutOfSynch(FILE* inFile);
    void GetDebugLine(UWideString& ioText);

    int64_t Call(int32_t inOperation, uint64_t inA = 0, uint64_t inB = 0, EeUnitsGoalIo* ioArgs = NULL) const;
    const EeUnitsGoalBase* Base() const { return reinterpret_cast<const EeUnitsGoalBase*>(this); }
    static uint64_t H(const void* inObject) { return (uint64_t)(uintptr_t)inObject; }
    template <class T> static T* Of(int64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }
    EEUnit* GetAttackTarget() const;
};

#endif
