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
    // Destroys the command button and its parts
    virtual ~EEUIFMGStatusButton() { ee_screens_sbt_destroy((uintptr_t)this); }
    // (its once-virtual members, the presses, the snapshot, the draws, the help, the location and the tabs: the kind's
    // in Rust, ee_screens ctl_slots.rs over status_button.rs)
    // Presses the button from its hot key
    void HotKeyDown() { this->ButtonDown(); }                      // 0x26f16c (the hot-key event, pressed)
    // for the presses' host (ee_screens status_button.rs): UIButton::ButtonUp, and the mouse in the rectangle
    bool IsMouseInside() const { return this->GetRectangle().Contains(this->GetMouseLocation()); }
    // the base's press and tab for the Rust bodies' shims
    void BaseButtonDown() { this->Call(EeUiButtonCall::VirtButtonDown); }
    void BaseTabbedFrom() { this->Call(EeUiButtonCall::TabbedFrom); }
    void BaseCaptureMouse() { this->CaptureMouse(); }

    // the plain members (+0x118 mLastErrorTime, +0x12c mTechnology .. +0x14b mDrawIcon) are the Rust record
    // EeScreensStatusButtonFields' (ee_screens main_form_fields.rs), under their names
};

// (RTTI EEUIEndCinematicModeEvent, vtable 0x44ae68, ProcessEvent 0x26fb93: the screen event EE_SCREENS_EV_END_CINEMATIC,
// ee/EEScreenEvent.h)

#endif
