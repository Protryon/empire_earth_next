// EEDatabaseTables.h: on-disk world table entry (parsed by tools/eedata/specgen.py — keep one field per line).
#ifndef EE_EEDATABASETABLES_H
#define EE_EEDATABASETABLES_H
#include <stdint.h>
#include "ee/EEWorldConstants.h"

struct EEWorldTableEntry {
    float mFloatValue;
    float mFloatValue2;
    int32_t mUnusedDatabaseID;
    int32_t mUnusedIndex;
    int32_t mLongValue;
    uint32_t mLongValue2;
    int32_t mUnused;
};
static_assert(sizeof(EEWorldTableEntry) == 28, "on-disk record: 28 bytes on every target");
#endif
