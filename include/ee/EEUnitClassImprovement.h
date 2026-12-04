// EEUnitClassImprovement.h
#ifndef EE_EEUNITCLASSIMPROVEMENT_H
#define EE_EEUNITCLASSIMPROVEMENT_H
#include <stdint.h>   // int32_t: the levels are saved as 16 raw 4-byte words
#include "rust/sim/records.h"

class EEUnitClass;
class EEUnitClassUpgrade;
class FSFile;

struct EeUnitsPlayerSaveIo;
class EEUnitClassImprovement;
struct EEImprovementContext {
    EEUnitClassImprovement* mImprovement;   // the record ChangeLevel raises
    EEUnitClass* mClass;
    EEUnitClassUpgrade* mUpgrade;
    FSFile* mFile;
    operator void*() { return this; }
};
int32_t EEImprovementHost(void* inContext, int32_t inOp, uint32_t inIndex, EeUnitsPlayerSaveIo* io);

class EEUnitClassImprovement {
public:
    EEUnitClassImprovement();  // 0x23a5bf: every mLevels = 1, mL44 = 0

    long GetLevel(long inIndex) { return this->mLevels[inIndex]; }  // 0x23a89d: mLevels[inIndex] (out of line)
    void ChangeLevel(EEUnitClass* inUnitClass, EEUnitClassUpgrade* inUpgrade, long inImprovement, long inDelta);

    int32_t mLevels[16];
    long mTotalCost;                        // +0x44 (= 0)
};
#endif
