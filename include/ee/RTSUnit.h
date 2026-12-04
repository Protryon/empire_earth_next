// RTSUnit.h
#ifndef EE_RTSUNIT_H
#define EE_RTSUNIT_H
#include "rust/sim/records.h"

class EEUnit;
typedef EEUnit RTSUnit;

struct RTSUnitReferenceCount {
    RTSUnitReferenceCount() : mReferenceCount(1) {}
    unsigned long mReferenceCount;
};
#endif
