// EEDoppelganger.h (RECONSTRUCTION; provisional names).
// Layout proven: EEDoppelganger sizeof 0x10 = its new-site size, ctor 0x201d85 exact in EEDoppelganger.cpp. Member
// names are provisional.
// What another player sees of a unit he no longer sees (RTTI EEDoppelganger > FSRestorable; vtable 0x446e7c; sizeof
// 0x10; Units/EEDoppelganger.cpp 0x201d85..0x201fd9). Its unit and player are saved as ids and repaired on load.
// New (units round 11): the bodies are Rust (ee_sim units dm_dop.rs); the four that read the unit, its class or its
// owner are EEComplexUnit.cpp's (EEDoppelganger.cpp is gone).
// Units round 19 (class families): no vtable. The record's mIsComplex is the kind tag (EEComplexDoppelganger's
// constructor sets it); the lifecycle slots call ee_units_dop_call (units dop_calls.rs), which matches it and runs the
// class's Rust body, and the getters test it over the records (inline in ee/EEComplexDoppelganger.h, which this header
// includes at its end). The FSRestorable base went: the game state repairs a loaded doppelganger by that call.
#ifndef EE_EEDOPPELGANGER_H
#define EE_EEDOPPELGANGER_H

#include "rust/sim/units.h"             // the inline bodies' Rust calls

class EEComplexDoppelganger;
class EEGraphicObject;
typedef EEGraphicObject EEModel;   // ee/EEGraphicObject.h (as ee/EEUnit.h)
class EEPlayer;
class EEUnit;
class FSFile;
class RTSTile;
class GETransformation;

class EEDoppelganger : public EeUnitsDopFields {
public:
    EEDoppelganger() { this->mIsComplex = false; ee_units_dm_dop(EE_UNITS_DM_DG_DO_RESET, this, NULL, NULL, NULL); }    // 0x201d85: no unit, viewing player or tile
    ~EEDoppelganger() { ee_units_dop_call(EE_UNITS_DC_CLEAR, this, NULL, 0, 0); }   // 0x201dce (??_E 0x203433): its unit and model media released
    // the slots (the original's vtables 0x446e7c and 0x446d5c): Load, Save, RepairPointers, both Initializes and
    // Clear are ee_units_dop_call's (units dop_calls.rs, by kind; units round 20: the members went), the getters
    // Rust's over the records (ee_game gamecpp records.rs `dop`) but these, which read the unit's class and owner
    EEModel* GetModel();                    // +0x28 (a simple one's 0x201d97: the player's model of the unit's class)
    float GetScale();                       // +0x38 (a simple one's 0x201db7: the unit class's +0x130)
    EEPlayer* GetPlayer();                  // 0x201e1d: the unit's owner
    // mTile, mUnit, mPlayer and the kind tag mIsComplex: the record EeUnitsDopFields (ee_sim units obj_fields.rs)
};

#include "ee/EEComplexDoppelganger.h"

#endif
