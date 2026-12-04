// EEUnitClassKinds.h
#ifndef EE_EEUNITCLASSKINDS_H
#define EE_EEUNITCLASSKINDS_H
#include <stdint.h>

#include "ee/EEUnit.h"

EEComplexUnit* EEConvertUnit(EEComplexUnit* inUnit, long inPlayer, bool inIsConversion);  // 0x24e7da (the unit itself, passed on to EEMakeUnitCopy/EEAddDeadUnitStatistic)

inline uint64_t EEObj(const void* inObject) { return (uint64_t)(uintptr_t)inObject; }
#endif
