// RTSUnit.h
#ifndef EE_RTSUNIT_H
#define EE_RTSUNIT_H
#include "rust/sim/records.h"

void EEUnitStoreMoved(const void* inModel);

class EEUnit;
typedef EEUnit RTSUnit;
extern "C" long ee_units_unit_file(bool inLoad, void* inUnit, int inDepth, unsigned long inMajorVersion, unsigned long inMinorVersion, void* ioFile);

struct RTSUnitLink {
    RTSUnitLink() : mNext(NULL), mPrev(NULL) {}
    RTSUnit* mNext;                         // +0x00
    RTSUnit* mPrev;                         // +0x04 (an RTSUnit, or the list's RTSDummyUnit head)
};

struct RTSUnitReferenceCount {
    RTSUnitReferenceCount() : mReferenceCount(1) {}
    unsigned long mReferenceCount;
};
#endif
