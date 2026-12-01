// New (port): the base of the game's own controls whose logic is Rust (R6 game screens round 29; ee_screens
// hud_ctl.rs): EEUICPing, EEUICSelectUnits, EEUICCommandUnits (and
// the control shell, ee/EEUIShell.h: the chat line's and the icon bar's kinds). Each keeps its own members as a Rust
// record (its protected base, EeScreens*Fields: the members under their C++ names) and the C++ objects it owns
// as members; its methods forward to ee_screens. The subclasses override nothing (LLE/UI round 8): the class's
// overrides ask the control's kind (mKind, its mask mOver) in Rust, ee_screens_rc_virtual, else run the toolkit's
// base (or the pure slots' 0). The one host, ee_screenscpp_hud_ctl, answers any control's ops (HostOp: the toolkit's
// virtuals and base members, the mouse, the keyboard, the game view, the editor command control's). Requires
// lle/UIControl.h.
#ifndef EE_EEUIRUSTCONTROL_H
#define EE_EEUIRUSTCONTROL_H

#include "rust/game/screens.h"
#include "lle/UIControl.h"

class EEUIRustControl : public UIControl {
public:
    // inKind (EE_SCREENS_RC_*) and inFields (the kind's record, the subclass's EeScreens*Fields base) pick the kind's
    // overrides below (LLE/UI round 8: the subclasses' virtuals are ee_screens_rc_virtual's match)
    EEUIRustControl(unsigned long inId, const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex,
                    unsigned long inBorderThickness, uint32_t inKind = EE_SCREENS_RC_NONE, void* inFields = NULL)
        : UIControl(kControlTypeCustom, inId, inRectangle, inForm, inIndex, inBorderThickness), mKind(inKind),
          mOver(ee_screens_rc_mask(inKind)), mFields(inFields) { this->mControlKind = ee_screens_rc_control_kind(inKind); }
    virtual ~EEUIRustControl() { ee_screens_hud_draw_free(this); }   // its draw objects (ee_screens hud_draw.rs)
    // the host (ee_screenscpp_hud_ctl): EE_SCREENS_HC_* and the editor command control's ops
    static int64_t HostOp(EEUIRustControl* inControl, uint32_t inOp, int64_t inA, int64_t inB, float* ioF);
    void* Host() { return this; }   // the host's object (what ee_screenscpp_hud_ctl casts back)
#define EE_RC_IS(V) (((this->mOver >> EE_SCREENS_RCV_##V) & 1) != 0)
#define EE_RC_TO(V, ...) ee_screens_rc_virtual(const_cast<EEUIRustControl*>(this), this->mFields, this->mKind, EE_SCREENS_RCV_##V, ##__VA_ARGS__)
    virtual long CopyData() { return EE_RC_IS(COPY_DATA) ? (long)EE_RC_TO(COPY_DATA, NULL, 0.0f, 0.0f) : UIControl::CopyData(); }
    virtual long DrawPolygons() { return EE_RC_IS(DRAW_POLYGONS) ? (long)EE_RC_TO(DRAW_POLYGONS, NULL, 0.0f, 0.0f) : UIControl::DrawPolygons(); }
    virtual long DrawTextA() { return EE_RC_IS(DRAW_TEXT) ? (long)EE_RC_TO(DRAW_TEXT, NULL, 0.0f, 0.0f) : UIControl::DrawTextA(); }
    virtual bool GetHelpString(UWideString& outString) const
    {
        return EE_RC_IS(HELP_STRING) ? EE_RC_TO(HELP_STRING, &outString, 0.0f, 0.0f) != 0 : UIControl::GetHelpString(outString);
    }
    virtual bool GetTabable() const { return EE_RC_IS(GET_TABABLE) ? false : UIControl::GetTabable(); }
    virtual long MouseLButtonDown() { return EE_RC_IS(MOUSE_L_DOWN) ? (long)EE_RC_TO(MOUSE_L_DOWN, NULL, 0.0f, 0.0f) : 0; }
    virtual long MouseLButtonUp() { return EE_RC_IS(MOUSE_L_UP) ? (long)EE_RC_TO(MOUSE_L_UP, NULL, 0.0f, 0.0f) : 0; }
    virtual long MouseLButtonDoublePressed()
    {
        return EE_RC_IS(MOUSE_L_DOUBLE) ? (long)EE_RC_TO(MOUSE_L_DOUBLE, NULL, 0.0f, 0.0f) : UIControl::MouseLButtonDoublePressed();
    }
    virtual long MouseMove(const GE2DPoint& inLocation)
    {
        return EE_RC_IS(MOUSE_MOVE) ? (long)EE_RC_TO(MOUSE_MOVE, NULL, inLocation.GetX(), inLocation.GetY()) : 0;
    }
    virtual long MouseRButtonDown() { return EE_RC_IS(MOUSE_R_DOWN) ? (long)EE_RC_TO(MOUSE_R_DOWN, NULL, 0.0f, 0.0f) : 0; }
    virtual long MouseRButtonUp() { return EE_RC_IS(MOUSE_R_UP) ? (long)EE_RC_TO(MOUSE_R_UP, NULL, 0.0f, 0.0f) : 0; }
    virtual void SetLocation(const GE2DPoint& inLocation)
    {
        EE_RC_IS(SET_LOCATION) ? (void)EE_RC_TO(SET_LOCATION, NULL, inLocation.GetX(), inLocation.GetY()) : UIControl::SetLocation(inLocation);
    }
#undef EE_RC_IS
#undef EE_RC_TO
    virtual void TabbedTo() {}
    virtual void TabbedFrom() {}
    virtual long UpdateKeyboard() { return 0; }

    uint32_t mKind;
    uint32_t mOver;
    void* mFields;
};

#endif
