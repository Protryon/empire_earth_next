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


// The class and its subclasses (EEUIFMGAttribute, EEUIFMGStatusBar) override nothing (LLE/UI round 11): their
// members are the kind's in Rust (ee_screens ctl_slots.rs: a subclass kind's mask, then upgrade.rs)
class EEUIBUpgrade : public UIButton, public EeScreensUpgradeFields {
public:
    // Creates an improvement button, faintly tinted with a thin border, without a cost label
    EEUIBUpgrade(unsigned long inId, const GE2DPoint& inLocation, unsigned long inWidth, unsigned long inHeight,
                 UIForm* inForm, unsigned long inIndex, bool inScenarioEditor, unsigned long inBorderThickness,
                 uint32_t inKind = EE_SCREENS_UPK_UPGRADE)
        : UIButton(inId, NULL, NULL, NULL, GERectangle(inLocation, (float)inWidth, (float)inHeight), inForm, inIndex,
                   inBorderThickness),
          EeScreensUpgradeFields{0, NULL, 0, 0, 0, inScenarioEditor, false}
    {
        this->mControlKind = ee_screens_upk_control_kind(inKind);
        ee_screens_upb_construct((uintptr_t)this);
    }
    // Marks the button and its cost label dirty
    void UpdateCost(const UWideString& inText) { ee_screens_upgrade_update_cost(EEUIBUpgradeCall(this, const_cast<UWideString*>(&inText)).Ptr()); }
    // +0x94: the unit the improvement applies to (the selected group's first unit, or the scenario editor's first
    // selected unit) and whether it can be raised; outReason gets the player's reason why not
    bool GetCanUpgrade(EEUnit*& outUnit, UWideString* outReason)
    {
        return ee_screens_upgrade_can_upgrade(EEUIBUpgradeCall(this, outReason).Ptr(), reinterpret_cast<int64_t*>(&outUnit));
    }
    // +0x98: whether the button is greyed out (the improvement can no longer be raised)
    bool GetDisabled() { return ee_screens_upgrade_disabled(EEUIBUpgradeCall(this).Ptr()); }
    // the base and protected calls of the Rust bodies' shims (EEUIBUpgrade.cpp, hud_bodies.rs)
    static void BaseButtonDown(EEUIBUpgrade* inButton) { inButton->Call(EeUiButtonCall::VirtButtonDown); }
    static void BaseMouseOver(EEUIBUpgrade* inButton) { inButton->Call(EeUiButtonCall::MouseOver); }
    static void ButtonDownOf(EEUIBUpgrade* inButton) { inButton->ButtonDown(); }
    static void CaptureOf(EEUIBUpgrade* inButton) { inButton->CaptureMouse(); }
};

#endif
