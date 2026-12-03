// EEComplexDoppelganger.h (RECONSTRUCTION from RTTI/vtables/ctors; slot signatures as EEDoppelganger's). Names are
// provisional.
// A doppelganger of a complex unit (RTTI EEComplexDoppelganger > EEDoppelganger > FSRestorable; vtable 0x446d5c;
// sizeof 0x70: EEDoppelgangerManager's pool; ctor 0x1f1f19; Units/EEComplexDoppelganger.cpp 0x1f1f19..0x1f57d3).
// Units round 19: no vtable (ee/EEDoppelganger.h): its slots are EEDoppelganger's members, by the kind tag.
#ifndef EE_EECOMPLEXDOPPELGANGER_H
#define EE_EECOMPLEXDOPPELGANGER_H

#include "ee/EEDoppelganger.h"
#include "rust/sim/records.h"

class EEComplexDoppelganger : public EEDoppelganger, public EeUnitsComplexDopFields {
public:
    EEComplexDoppelganger() { this->mIsComplex = true; ee_units_dop_more(EE_UNITS_DOPX_DO_RESET, this, 0, 0); }   // 0x1f1f19
    // (??_E 0x20348e): cleared, then a plain doppelganger again for ~EEDoppelganger's Clear (as the vtable was)
    ~EEComplexDoppelganger() { ee_units_dop_call(EE_UNITS_DC_CLEAR, this, NULL, 0, 0); this->mIsComplex = false; }
    // mModel .. mIsFoundation and mTransformation (the unit's location; Initialize, GetTransformation): the record
    // EeUnitsComplexDopFields (ee_sim units obj_fields.rs)
};

#endif
