// C:\EEX\Low-Level Engine\User Interface\UIButton.h (RECONSTRUCTION). A three-state bitmap button with an optional
#ifndef LLE_UIBUTTON_H
#define LLE_UIBUTTON_H
#include "lle/UIControl.h"
#include "rust/ui/ids.h"   // UIButtonState (once lle/UIButtonState.h)
#include "rust/ui/buttonobj.h"
#include "rust/ui/lle_hosts.h"
class LLE_API UIButton : public UIControl {
public:
    UIButton(unsigned long inId, GEBitmap* inNormalBitmap, GEBitmap* inFocusedBitmap, GEBitmap* inPressedBitmap,
             const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex, unsigned long inBorderThickness)
        : UIControl(kControlTypeButton, inId, inRectangle, inForm, inIndex, inBorderThickness, 1),
          mRust(ee_ui_button_new(this, ee_ui_button_host, inNormalBitmap, inFocusedBitmap, inPressedBitmap)) { this->mControlKind = EeUiControlKind::Button; }
    GEText* GetGEText() { return (GEText*)this->Call(EeUiButtonCall::Text); }
    void SetText(const UWideString& inText, GEFont* inFont) { this->Call(EeUiButtonCall::SetText, (intptr_t)&inText, (intptr_t)inFont); }
    intptr_t Call(EeUiButtonCall c, intptr_t a = 0, intptr_t b = 0, float* f = NULL) const { return ee_ui_button_call(this->mRust, c, a, b, f); }
    intptr_t SubCall(EeUiButtonCall c, intptr_t a = 0, intptr_t b = 0, float f0 = 0.0f, float f1 = 0.0f, float f2 = 0.0f, float f3 = 0.0f) const { return ee_ui_button_call(this->mRust, c, a, b, UIF4(f0, f1, f2, f3)); }
    EeUiButton* mRust;                      // the state (buttonobj.rs)
};
#endif
