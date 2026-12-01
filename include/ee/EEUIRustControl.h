// New (port): the base of the game's own controls whose logic is Rust (R6 game screens round 29; ee_screens
// hud_ctl.rs): EEUICPing, EEUICSelectUnits, EEUICCommandUnits (and
// the control shell, ee/EEUIShell.h: the chat line's and the icon bar's kinds). Each keeps its own members as a Rust
// record (its protected base, EeScreens*Fields: the members under their C++ names) and the C++ objects it owns
// as members; its methods forward to ee_screens. The class overrides nothing (LLE/UI round 11): the control's kind
// and its record (mKindRecord) pick the members in Rust (ee_screens ctl_slots.rs, ee_screens_rc_virtual). The one
// host, ee_screenscpp_hud_ctl, answers any control's ops (HostOp: the toolkit's
// virtuals and base members, the mouse, the keyboard, the game view, the editor command control's). Requires
// lle/UIControl.h.
#ifndef EE_EEUIRUSTCONTROL_H
#define EE_EEUIRUSTCONTROL_H

#include "rust/game/screens.h"
#include "lle/UIControl.h"

class EEUIRustControl : public UIControl {
public:
    // inKind (EE_SCREENS_RC_*) and inFields (the kind's record, the subclass's EeScreens*Fields base) pick the kind's
    // members
    EEUIRustControl(unsigned long inId, const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex,
                    unsigned long inBorderThickness, uint32_t inKind = EE_SCREENS_RC_NONE, void* inFields = NULL)
        : UIControl(kControlTypeCustom, inId, inRectangle, inForm, inIndex, inBorderThickness)
    {
        this->mControlKind = ee_screens_rc_control_kind(inKind);
        this->mKindRecord = inFields;
    }
    virtual ~EEUIRustControl() { ee_screens_hud_draw_free(this); }   // its draw objects (ee_screens hud_draw.rs)
    // the host (ee_screenscpp_hud_ctl): EE_SCREENS_HC_* and the editor command control's ops
    static int64_t HostOp(EEUIRustControl* inControl, uint32_t inOp, int64_t inA, int64_t inB, float* ioF);
    void* Host() { return this; }   // the host's object (what ee_screenscpp_hud_ctl casts back)
};

#endif
