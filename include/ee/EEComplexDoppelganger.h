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
    ~EEComplexDoppelganger() { this->Clear(); this->mIsComplex = false; }
    // mModel .. mIsFoundation and mTransformation (the unit's location; Initialize, GetTransformation): the record
    // EeUnitsComplexDopFields (ee_sim units obj_fields.rs)
};

// EEDoppelganger's getters by kind (EEComplexDoppelganger's: 0x1f1f3f..0x1f1f85; GetModel's and GetScale's simple
// halves read the unit's class and owner: EEComplexUnit.cpp)
inline EEComplexDoppelganger* EEDoppelganger::GetComplexDoppelganger() { return this->mIsComplex ? static_cast<EEComplexDoppelganger*>(this) : NULL; }
inline long EEDoppelganger::GetAnimation() { return this->mIsComplex ? (long)this->GetComplexDoppelganger()->mAnimation : 0; }
inline bool EEDoppelganger::IsBuilt() { return !this->mIsComplex || (this->GetComplexDoppelganger()->mPackedHitPoints & 0x80000000) > 0; }
inline long EEDoppelganger::GetFrame() { return this->mIsComplex ? (long)this->GetComplexDoppelganger()->mFrame : 0; }
inline bool EEDoppelganger::IsFoundation() { return this->mIsComplex && this->GetComplexDoppelganger()->mIsFoundation; }
inline void EEDoppelganger::GetTransformation(GETransformation& outTransformation) { if (this->mIsComplex) outTransformation = this->GetComplexDoppelganger()->mTransformation; }
inline long EEDoppelganger::GetHitPoints() { return this->mIsComplex ? this->GetComplexDoppelganger()->mPackedHitPoints & 0x7fffffff : -1; }
inline long EEDoppelganger::GetTileX() { return this->mIsComplex ? this->GetComplexDoppelganger()->mTileX : -10000; }
inline long EEDoppelganger::GetTileY() { return this->mIsComplex ? this->GetComplexDoppelganger()->mTileY : -10000; }

#endif
