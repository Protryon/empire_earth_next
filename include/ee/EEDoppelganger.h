// EEDoppelganger.h
#ifndef EE_EEDOPPELGANGER_H
#define EE_EEDOPPELGANGER_H
#include "rust/sim/units.h"             // the inline bodies' Rust calls

class EEGraphicObject;
typedef EEGraphicObject EEModel;   // ee/EEGraphicObject.h (as ee/EEUnit.h)
class EEPlayer;

class EEDoppelganger : public EeUnitsDopFields {
public:
    EEDoppelganger() { this->mIsComplex = false; ee_units_dm_dop(EE_UNITS_DM_DG_DO_RESET, this, NULL, NULL, NULL); }    // 0x201d85: no unit, viewing player or tile
    ~EEDoppelganger() { ee_units_dop_call(EE_UNITS_DC_CLEAR, this, NULL, 0, 0); }   // 0x201dce (??_E 0x203433): its unit and model media released
    EEModel* GetModel();                    // +0x28 (a simple one's 0x201d97: the player's model of the unit's class)
    float GetScale();                       // +0x38 (a simple one's 0x201db7: the unit class's +0x130)
    EEPlayer* GetPlayer();                  // 0x201e1d: the unit's owner
};

#include "ee/EEComplexDoppelganger.h"
#endif
