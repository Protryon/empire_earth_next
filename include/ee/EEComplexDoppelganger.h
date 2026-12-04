// EEComplexDoppelganger.h
#ifndef EE_EECOMPLEXDOPPELGANGER_H
#define EE_EECOMPLEXDOPPELGANGER_H
#include "ee/EEDoppelganger.h"
#include "rust/sim/records.h"

class EEComplexDoppelganger : public EEDoppelganger, public EeUnitsComplexDopFields {
public:
    EEComplexDoppelganger() { this->mIsComplex = true; ee_units_dop_more(EE_UNITS_DOPX_DO_RESET, this, 0, 0); }   // 0x1f1f19
    ~EEComplexDoppelganger() { ee_units_dop_call(EE_UNITS_DC_CLEAR, this, NULL, 0, 0); this->mIsComplex = false; }
};
#endif
