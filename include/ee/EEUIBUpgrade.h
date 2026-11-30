// C:\EEX\Empire Earth\User Interface Thread\EEUIBUpgrade.h (RECONSTRUCTION; file name inferred). The in-game
// improvement button (RTTI EEUIBUpgrade > UIButton; vtable 0x449d54; sizeof 0x130; EEUIFMGAttribute derives from
// it). EEUIBUpgrade.cpp is 0x256845..0x257223. Names of the new virtuals and members are provisional (the
// out-of-line members sit in alphabetical order, which fixes where the new virtuals' names sort). Requires
// lle/UIButton.h.
#ifndef EE_EEUIBUPGRADE_H
#define EE_EEUIBUPGRADE_H
#include "rust/game/records.h"
#include "rust/game/screens.h"
#include "lle/UIButton.h"

class EEUnit;
class EEUIBUpgrade;

// One call into ee_screens upgrade.rs: the button, the out text (the tooltip, the refusal's reason, the new cost;
// NULL for none, the call's own mReason for a reason nobody reads), the held text, the mouse location
struct EEUIBUpgradeCall : public EeScreensUpgradeCallObjects {   // the pointers: the Rust record (hud_fields.rs)
    UWideString mText;
    UWideString mReason;
    EEUIBUpgradeCall(EEUIBUpgrade* inButton, UWideString* inOut = NULL, const GE2DPoint* inLocation = NULL)
        : EeScreensUpgradeCallObjects{inButton, inOut, inLocation} {}
    EEUIBUpgradeCall(EEUIBUpgrade* inButton, bool) : EeScreensUpgradeCallObjects{inButton} { this->mOut = &this->mReason; }
    // the record of a call (a temporary's, for the full expression)
    EEUIBUpgradeCall* Ptr() { return this; }
};


// The subclasses (EEUIFMGAttribute, EEUIFMGStatusBar) override nothing (LLE/UI round 8): the class's overrides ask
// the button's kind (mKind, EE_SCREENS_UPK_*; its mask mOver) in Rust, ee_screens_upk_virtual, else run its own.
#define EE_UPK_IS(V) (((this->mOver >> EE_SCREENS_UPV_##V) & 1) != 0)
#define EE_UPK_TO(V, inCall, inBar) ee_screens_upk_virtual((uintptr_t)this, this->mKind, EE_SCREENS_UPV_##V, inCall, inBar)
class EEUIBUpgrade : public UIButton, public EeScreensUpgradeFields {
public:
    // Creates an improvement button, faintly tinted with a thin border, without a cost label
    EEUIBUpgrade(unsigned long inId, const GE2DPoint& inLocation, unsigned long inWidth, unsigned long inHeight,
                 UIForm* inForm, unsigned long inIndex, bool inScenarioEditor, unsigned long inBorderThickness,
                 uint32_t inKind = EE_SCREENS_UPK_UPGRADE)
        : UIButton(inId, NULL, NULL, NULL, GERectangle(inLocation, (float)inWidth, (float)inHeight), inForm, inIndex,
                   inBorderThickness),
          EeScreensUpgradeFields{0, NULL, 0, 0, 0, inScenarioEditor, false}, mKind(inKind), mOver(ee_screens_upk_mask(inKind))
    {
        this->mControlKind = ee_screens_upk_control_kind(inKind);
        ee_screens_upb_construct((uintptr_t)this);
    }
    // Snapshots the button and its cost label for drawing
    virtual long CopyData() { return (long)(EE_UPK_IS(COPY_DATA) ? EE_UPK_TO(COPY_DATA, NULL, 0) : ee_screens_upb_copy_data((uintptr_t)this)); }
    virtual long DrawPolygons() { return EE_UPK_IS(DRAW_POLYGONS) ? (long)EE_UPK_TO(DRAW_POLYGONS, NULL, 0) : UIButton::DrawPolygons(); }
    // Draws the button text and its cost label
    virtual long DrawTextA() { return (long)(EE_UPK_IS(DRAW_TEXT) ? EE_UPK_TO(DRAW_TEXT, NULL, 0) : ee_screens_upb_draw_text((uintptr_t)this)); }
    // (the presses, availability, tooltip, level tracking and cost update: ee_screens upgrade.rs over the host,
    // EEUIBUpgrade.cpp)
    virtual bool GetHelpString(UWideString& outString) const
    {
        return ee_screens_upgrade_help(EEUIBUpgradeCall(const_cast<EEUIBUpgrade*>(this), &outString).Ptr());
    }
    // Marks the button and its cost label dirty
    virtual void SetDirty(bool inDirty) { ee_screens_upb_set_dirty((uintptr_t)this, inDirty); }
    void UpdateCost(const UWideString& inText) { ee_screens_upgrade_update_cost(EEUIBUpgradeCall(this, const_cast<UWideString*>(&inText)).Ptr()); }
    // Presses the button unless the improvement is unavailable, and updates the help text
    virtual void ButtonDown() { ee_screens_upb_button_down((uintptr_t)this); }
    virtual void ButtonUp() { ee_screens_upgrade_button_up(EEUIBUpgradeCall(this, true).Ptr()); }
    // the in-class overrides follow the ctor with the ??_G (0x256943, 0x256949); the status bar's presses and drag:
    // the icon nudged as pressed, then the button's own (ee_screens upgrade.rs bar_mouse, EE_SCREENS_UP_BAR_*)
    virtual long MouseLButtonDown() { return EE_UPK_IS(MOUSE) ? this->BarMouse(EE_SCREENS_UP_BAR_L_DOWN, NULL) : UIButton::MouseLButtonDown(); }
    virtual long MouseLButtonUp() { return EE_UPK_IS(MOUSE) ? this->BarMouse(EE_SCREENS_UP_BAR_L_UP, NULL) : UIButton::MouseLButtonUp(); }
    virtual long MouseMove(const GE2DPoint& inLocation)
    {
        return EE_UPK_IS(MOUSE) ? this->BarMouse(EE_SCREENS_UP_BAR_MOVE, &inLocation)
                                : (long)ee_screens_upgrade_mouse_move(EEUIBUpgradeCall(this, NULL, &inLocation).Ptr());
    }
    // Shows the hover state only when the improvement can be bought
    virtual void MouseOver() { ee_screens_upb_mouse_over((uintptr_t)this); }
    // Presses the button on a right press, capturing the mouse
    virtual long MouseRButtonDown() { return EE_UPK_IS(MOUSE) ? this->BarMouse(EE_SCREENS_UP_BAR_R_DOWN, NULL) : (long)ee_screens_upb_right_down((uintptr_t)this); }
    virtual long MouseRButtonUp()
    {
        return EE_UPK_IS(MOUSE) ? this->BarMouse(EE_SCREENS_UP_BAR_R_UP, NULL) : (long)ee_screens_upgrade_mouse_r_up(EEUIBUpgradeCall(this).Ptr());
    }
    // the attribute button's tab slots and keyboard are inert
    virtual void TabbedTo() { if (!EE_UPK_IS(TABS)) UIButton::TabbedTo(); }
    virtual void TabbedFrom() { if (!EE_UPK_IS(TABS)) UIButton::TabbedFrom(); }
    virtual long UpdateKeyboard() { return EE_UPK_IS(TABS) ? 0 : UIButton::UpdateKeyboard(); }
    virtual ~EEUIBUpgrade() {}
    // the status bar's mouse handler EE_SCREENS_UP_BAR_* in Rust (ee_screens upgrade.rs bar_mouse; MoveIcon 0x269c43
    // is its)
    long BarMouse(uint32_t inWhich, const GE2DPoint* inLocation)
    {
        return (long)EE_UPK_TO(MOUSE, EEUIBUpgradeCall(this, NULL, inLocation).Ptr(), inWhich);
    }
    // +0x94: the unit the improvement applies to (the selected group's first unit, or the scenario editor's first
    // selected unit) and whether it can be raised; outReason gets the player's reason why not
    bool GetCanUpgrade(EEUnit*& outUnit, UWideString* outReason)
    {
        return ee_screens_upgrade_can_upgrade(EEUIBUpgradeCall(this, outReason).Ptr(), reinterpret_cast<int64_t*>(&outUnit));
    }
    // +0x98: whether the button is greyed out (the improvement can no longer be raised)
    bool GetDisabled() { return ee_screens_upgrade_disabled(EEUIBUpgradeCall(this).Ptr()); }
    // the base and protected calls of the Rust bodies' shims (EEUIBUpgrade.cpp, hud_bodies.rs)
    static void BaseButtonDown(EEUIBUpgrade* inButton) { inButton->UIButton::ButtonDown(); }
    static void BaseMouseOver(EEUIBUpgrade* inButton) { inButton->UIButton::MouseOver(); }
    static void ButtonDownOf(EEUIBUpgrade* inButton) { inButton->ButtonDown(); }
    static void CaptureOf(EEUIBUpgrade* inButton) { inButton->CaptureMouse(); }

    uint32_t mKind;
    uint32_t mOver;

};

#undef EE_UPK_IS
#undef EE_UPK_TO

#endif
