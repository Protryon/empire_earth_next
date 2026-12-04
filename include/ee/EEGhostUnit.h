// EEGhostUnit.h
#ifndef EE_EEGHOSTUNIT_H
#define EE_EEGHOSTUNIT_H
#include "rust/sim/records.h"

class EEGhostUnit : public EeUnitsGhostFields {
public:
    EEGhostUnit() = delete;
    GETransformation mTransformation;
};
#endif
