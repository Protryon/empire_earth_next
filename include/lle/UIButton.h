// C:\EEX\Low-Level Engine\User Interface\UIButton.h (RECONSTRUCTION). A three-state bitmap button with an optional
// text label. UIButton.cpp (0x1005e47c..0x1005ef4b) holds the ctor and the out-of-line members; the inline members
// are emitted first by UIBlinkingButton.cpp (0x1005db0f..0x1005df23). Vtable 0x10098cac (37 slots: UIControl's
// 34, then ButtonDown, ButtonUp, MouseOver). sizeof 0x104 (padded from the last bool at +0x102).
//
// The class is whole in Rust (rust/crates/ee_ui/src/buttonobj.rs, R6 ui round 11): its state (the text rectangle,
// the bitmaps, the state, the texts, the sounds, the presses) and every method are the Rust object mRust; UIButton.cpp
// holds the forwarders, the ctor and dtor and the host (the op switch). The virtuals stay virtual: the toolkit's and
// the game's subclasses override them. Requires lle/UIControl.h, lle/GEBitmap.h.
#ifndef LLE_UIBUTTON_H
#define LLE_UIBUTTON_H

#include "lle/UIControl.h"
#include "rust/ui/ids.h"   // UIButtonState (once lle/UIButtonState.h)
#include "rust/ui/buttonobj.h"
#include "rust/ui/lle_hosts.h"


class LLE_API UIButton : public UIControl {
public:
    // Creates a button with normal, focused and pressed bitmaps (pressed defaults to normal) and no text or sounds
    UIButton(unsigned long inId, GEBitmap* inNormalBitmap, GEBitmap* inFocusedBitmap, GEBitmap* inPressedBitmap,
             const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex, unsigned long inBorderThickness)
        : UIControl(kControlTypeButton, inId, inRectangle, inForm, inIndex, inBorderThickness, 1),
          mRust(ee_ui_button_new(this, ee_ui_button_host, inNormalBitmap, inFocusedBitmap, inPressedBitmap)) { this->mControlKind = EeUiControlKind::Button; }
    GEText* GetGEText() { return (GEText*)this->Call(EeUiButtonCall::Text); }
    void SetText(const UWideString& inText, GEFont* inFont) { this->Call(EeUiButtonCall::SetText, (intptr_t)&inText, (intptr_t)inFont); }

    intptr_t Call(EeUiButtonCall c, intptr_t a = 0, intptr_t b = 0, float* f = NULL) const { return ee_ui_button_call(this->mRust, c, a, b, f); }
    // the subclasses' calls (UIButtonRust::Call's)
    intptr_t SubCall(EeUiButtonCall c, intptr_t a = 0, intptr_t b = 0, float f0 = 0.0f, float f1 = 0.0f, float f2 = 0.0f, float f3 = 0.0f) const { return ee_ui_button_call(this->mRust, c, a, b, UIF4(f0, f1, f2, f3)); }
    EeUiButton* mRust;                      // the state (buttonobj.rs)
};

#endif
