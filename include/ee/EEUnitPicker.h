#ifndef EE_EEUNITPICKER_H
#define EE_EEUNITPICKER_H
#include "rust/game/records.h"
class TSCriticalSection;
#ifdef LLE_GEVIEWPORT_H
struct EEUnitPickerEntry : public GEPhysicalModel { unsigned long mUnitID; };
#endif
class EEUnitPicker {
public:
    EEUnitPicker(unsigned long inCapacity);
    ~EEUnitPicker();
#ifdef LLE_GEVIEWPORT_H
    GEViewport mViewport;
    TSCriticalSection* mLock;
    EEUnitPickerEntry* mEntries;
    unsigned long mCapacity;
    unsigned long mCount;
    long mShowHiddenUnits;
    bool mOrthographic;
#endif
};
extern EEUnitPicker gUnitPicker;
#endif
