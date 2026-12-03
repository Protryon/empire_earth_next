// C:\EEX\Low-Level Engine\User Interface\UIStatusBar.h (RECONSTRUCTION). A progress bar: a coloured rhombus whose
// width follows a value in [min, max], with an optional centred text (control type 9). No vtable (LLE/UI round 11).
// The class is whole in Rust (rust/crates/ee_ui/src/statusobj.rs): its state, its two rhombi and every method are
// the Rust object mRust, freed by the control's kind (ee_ui ctlslots.rs drop). Requires lle/UIControl.h, lle/GEText.h.
#ifndef LLE_UISTATUSBAR_H
#define LLE_UISTATUSBAR_H

#include "lle/UIControl.h"
#include "lle/GEText.h"
#include "rust/ui/statusobj.h"
#include "rust/ui/lle_hosts.h"


class LLE_API UIStatusBar : public UIControl {
public:
    UIStatusBar(unsigned long inId, const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex, unsigned long inBorderThickness) : UIControl(kControlTypeStatusBar, inId, inRectangle, inForm, inIndex, inBorderThickness) { this->mControlKind = EeUiControlKind::StatusBar; this->mRust = ee_ui_status_bar_new(this, ee_ui_status_bar_host, inBorderThickness); }
    GEText* GetGEText() { return reinterpret_cast<GEText*>(this->Call(EeUiStatusBarCall::Text)); }
    void SetCurrentRangeValue(long inValue) { this->Call(EeUiStatusBarCall::SetCurrentRangeValue, inValue); }
    void SetFocusedTextColor(const GEColor& inColor) { (intptr_t)ee_ui_status_bar_call(this->mRust, EeUiStatusBarCall::SetFocusedTextColor, 0, 0, UIF4((inColor.GetRed()), (inColor.GetGreen()), (inColor.GetBlue()))); }
    void SetRange(unsigned long inMin, unsigned long inMax) { this->Call(EeUiStatusBarCall::SetRange, inMin, inMax); }
    void SetStatusBarColor(const GEColor& inColor) { (intptr_t)ee_ui_status_bar_call(this->mRust, EeUiStatusBarCall::SetStatusBarColor, 0, 0, UIF4((inColor.GetRed()), (inColor.GetGreen()), (inColor.GetBlue()))); }
    void SetText(const UWideString& inText, GEFont* inFont) { this->Call(EeUiStatusBarCall::SetText, (intptr_t)&inText, (intptr_t)inFont); }

    intptr_t Call(EeUiStatusBarCall c, intptr_t a = 0, intptr_t b = 0, float* f = NULL) const { return ee_ui_status_bar_call(this->mRust, c, a, b, f); }
    EeUiStatusBar* mRust;                   // the state (statusobj.rs)
};

#endif
