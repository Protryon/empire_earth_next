// EEAreaEffect.h (RECONSTRUCTION; file name inferred). A timed effect on a unit or an area (RTTI EEAreaEffect >
// UReferenceCounter; vtable 0x44be24) and a unit's list of them (RTTI EEUnitAreaEffectList >
// UReferenceContainer<EEAreaEffect*>; vtable 0x446e6c).
//
// port (calamities lane, round 3): the eight kinds the original derived (EEAECloaking 0x44ba94, EEAEHealing 0x44baec,
// EEAEEconomyFromUnits 0x44bb80, EEAEConversionImmunity 0x44bbd8, EEAECalamityImmunity 0x44bc28, EEAEMorale 0x44bc78,
// EEAEMoraleFromBuildings 0x44bd6c, EEAEMoraleFromMilitaryHeroes 0x44bdc8) are this one class over the Rust record
// EeAreaEffectFields, keyed by the template's kind (mKind): every slot's body is ee_tech area_effect.rs's, and its
// world calls are answered by the host in EEAreaEffect.cpp. The slots are plain members now (the original's offsets
// in the comments).
//
// port (player/tech round 8): an effect is a Rust-owned object (ee_game screens ae_direct.rs makes it, references
// it and frees it at its last dereference: ee_screens_ae_dereference), its first base the reference count
// EeAreaEffectCount (no vtable); a unit's lists and the manager's active list are the Rust record EeAreaEffectList
// (mItems[i], mCount; the ee_screens_ael_* exports change them).
#ifndef EE_EEAREAEFFECT_H
#define EE_EEAREAEFFECT_H

#include <stdio.h>

#include "ee/EEAreaEffectTemplate.h"   // mTemplate's members (LoadMedia, UnloadMedia, IsInRange)
#include "rust/sim/records.h"

class EEComplexUnit;

// From the original: ctor 0x27bf4b (the template, referenced; mLocation = (0, 0), mUnit = 0, mPlayer = 0, then
// LoadMedia(false)), dtor 0x27bf9f (dereferences the template and the unit, then UnloadMedia), ??_G 0x27bf83: Rust's
// (area_effect_obj.rs construct, destroy). Inherited from EeAreaEffectFields: mKind (the template's kind), mPlayer
// (the owner's player id), the morale from buildings' mMax, mCount, mDirty, and mLocation (+0x08), mTemplate (+0x10,
// referenced; EEE2DMarchingIcons 0xe3b1d/0xe4132 read its kind and icon count) and mUnit (+0x14, referenced; the
// owner unit). The out-of-synch dump (+0x10 0x27c014) and the checksum (+0x14 0x27c073) are ee_screens_ae_dump and
// ee_screens_ae_checksum.
class EEAreaEffect : public EeAreaEffectCount, public EeAreaEffectFields {
public:
    EEAreaEffect() = delete;   // made by Rust (ee_screens_aem_create)
    // +0x08 0x27bfcd (the cloaking 0x27aa5f, the healing 0x27ad20): whether the effect covers inUnit, for player
    // inPlayer from inPoint (EEUnitClass 0x631f1e)
    bool Covers(unsigned long inPlayer, EEComplexUnit* inUnit, const GE2DPoint& inPoint)
    {
        return ee_screens_ae_covers((uintptr_t)this, inPlayer, (uintptr_t)inUnit, inPoint.mX, inPoint.mY);
    }
};

#endif
