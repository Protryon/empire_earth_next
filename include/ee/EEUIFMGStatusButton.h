// C:\EEX\Empire Earth\User Interface Thread\EEUIFMGStatusButton.h (RECONSTRUCTION; file name inferred). The main game
// form's command buttons (controls 0x4e..0x56 and 0x6e..0xcd; RTTI EEUIFMGStatusButton > UIButton, vtable 0x44ad98;
// EEUIFMGStatusButton.cpp 0x26de97..0x271319). A button shows either a tech tree node
// (a unit to build, a technology to research: mPowerRegeneration) or an EEButtonObject command (mB148, mButton). Layout from the
// ctor 0x26de97 and the dtor 0x26e225 (sizeof 0x14c); provisional names. Requires lle/UIButton.h, lle/UIEvent.h.
#ifndef EE_EEUIFMGSTATUSBUTTON_H
#define EE_EEUIFMGSTATUSBUTTON_H

#include "rust/game/records.h"
#include "rust/game/screens.h"   // EeScreensStatusButtonFields

#include "lle/UIButton.h"

class EEUIFMGStatusButton : public UIButton, public EeScreensStatusButtonFields, public EeScreensStatusButtonObjects {
public:
    // 0x26de97 (ret 0xc; the user-defined control factory)
    EEUIFMGStatusButton(UIManager* inManager, const GERectangle& inRectangle, UIControlsTable& inTable);
    // the plain members (+0x118 mLastErrorTime, +0x12c mTechnology .. +0x14b mDrawIcon) are the Rust record
    // EeScreensStatusButtonFields' (ee_screens main_form_fields.rs), under their names
};

// (RTTI EEUIEndCinematicModeEvent, vtable 0x44ae68, ProcessEvent 0x26fb93: the screen event EE_SCREENS_EV_END_CINEMATIC,
// ee/EEScreenEvent.h)

#endif
