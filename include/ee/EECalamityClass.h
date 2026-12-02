// C:\EEX\Empire Earth\Calamities\EECalamityClass.h (RECONSTRUCTION; file name inferred). The behaviour of one
// kind of calamity (a row of db\dbcalamity.dat), shared by every active EECalamity of that kind. EECalamityClass.cpp
// is 0xadcd9.. (ctor 0xadcd9, vtable 0x43c6c4, 19 slots). Also declares the dbcalamity.dat record as the classes read
// it (EECalamityClass::Initialize 0xadd1c and the subclasses' Initialize).
// Virtual names are provisional (by behaviour; unknown ones by slot offset). Fields proven by Initialize 0xadd1c.
// Requires lle/LowLevelEngine.h.
#ifndef EE_EECALAMITYCLASS_H
#define EE_EECALAMITYCLASS_H

#include <stdint.h>   // int32_t/uint32_t: the on-disk fields' fixed widths

#include "rust/sim/records.h"
#include "rust/game/records.h"

class EECalamity;
class EEContagionFunctor;
class EEPlayer;
class EESoundObject;
class EEComplexUnit;
class EEGraphicEffect;
class EEUnit;
class GE3DPoint;

// The last argument of EEComputeSoundParameters for a calamity's sound (provisional name). A named const, not a
// literal: every unit that uses it has its own .rdata copy (EECCAEExtraDamage 0x43c72c, EECCAEMindControl 0x43c790)
// where a 4.0f literal would be one shared __real COMDAT.
static const float kCalamitySoundFalloff = 4.0f;

// One record of db\dbcalamity.dat: Rust's EeCalamityData (ee_sim tech calamity_class.rs; the evidence for each field
// is there)
typedef EeCalamityData EECalamityData;

// New (port): the class's effects, sounds and numbers in one place for every class (ee_tech calamity_class.rs). The
// numbers are the Rust record EeCalamityClassFields the class derives from (the base members, then the union of the
// twenty subclasses' own). The subclasses are gone (calamities lane, round 2), and the three bases they derived from
// (EEGlobalCalamityClass, EELocationCalamityClass, EEUnitCalamityClass; round 4) with them: what a base decided is
// the kind's target (ee_tech calamity_class.rs target_kind), each per-class member below runs by tables keyed by
// mClassEnum, and the classes' world steps are the host's (EECalamityUpdate.cpp).
// Units round 19: no vtable (no class overrides its slots since the subclasses went; the slot offsets below are the
// original's).
class EECalamityClass : public EeCalamityClassFields {
public:
    // Game core round 25: the Rust makes and deletes it (gamecpp calamity_objects.rs class_new, class_delete: the
    // destructor's media steps), and calls its Start, Stop, Update (+0x04, +0x08, +0x38), Initialize, Reset, LoadMedia,
    // PlaySound, UnloadMedia (+0x20..+0x34) and UpdateSound (+0x48) bodies directly; C++ never news or deletes one.
    // 0xadcd9 (every number 0, no effect, sound or functor)
    EECalamityClass() : EeCalamityClassFields() {  }
    // +0x0c (base 0x1ad67e: none)
    EEContagionFunctor* GetContagionFunctor() { return this->mFunctor; }
    // +0x10 (0xadceb: mCost)
    long GetCost() { return this->mCost; }
    // +0x14: what the class is cast at (EE_CALAMITY_TARGET_*: 1 nothing, 2 a location, 3 a unit; its base's)
    // +0x18 GetDefaultTarget: gamecpp ee_gamecpp_calamity_class_default_target
    // +0x1c (0xadcf5: mUnitSet)
    unsigned long GetUnitSet() { return this->mUnitSet; }
    // +0x30 Place (the volcano's 0xb5137), +0x3c CanCastAt, the volcano's GetRandomLocation (0xb4e74): gamecpp
    // ee_gamecpp_calamity_class_place, _can_cast, _random_location
    // (the class's effects, sounds and contagion functor: EeCalamityClassFields' last members, units round 15)
};

#endif
