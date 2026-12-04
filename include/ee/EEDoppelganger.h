// EEDoppelganger.h
#ifndef EE_EEDOPPELGANGER_H
#define EE_EEDOPPELGANGER_H
#include "rust/sim/units.h"

class EEDoppelganger : public EeUnitsDopFields {
public:
    EEDoppelganger() { this->mIsComplex = false; ee_units_dm_dop(EE_UNITS_DM_DG_DO_RESET, this, NULL, NULL, NULL); }
    ~EEDoppelganger() { ee_units_dop_call(EE_UNITS_DC_CLEAR, this, NULL, 0, 0); }
};
#include "ee/EEComplexDoppelganger.h"
#endif
