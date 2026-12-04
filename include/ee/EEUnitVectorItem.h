// EEUnitVectorItem.h
#ifndef EE_EEUNITVECTORITEM_H
#define EE_EEUNITVECTORITEM_H
#include <stddef.h>
#include <stdint.h>

#include "rust/sim/records.h"

class EEComplexUnit;

class EEUnitVectorItem {
public:
    explicit EEUnitVectorItem(EEComplexUnit* inUnit);
    EEUnitVectorItem(const EEUnitVectorItem& inItem);
    ~EEUnitVectorItem();   // +0x00 0x205768 (its goals deleted)
    EEUnitVectorItem& operator=(const EEUnitVectorItem& inItem);
    EeUnitsGoalQueue* mGoals;
};
#endif
