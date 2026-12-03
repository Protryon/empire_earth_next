// C:\EEX\Low-Level Engine\User Interface\UICheckBox.h (RECONSTRUCTION). A UIButton with a checked state and an
// optional text label (control type 2). UICheckBox.cpp (0x1005ef4b..0x100602e4) emits the inline members of UISlider,
// UIScrollButton, UIScrollBar, UITextLabel, UICheckBox and (after the U2D key chains) UIRadioButton first, then its
// own code (0x1005fdef..). ChangeWidth and DrawTextA (0x10080916, 0x10080a05) sit in a later unit. Vtable
// 0x10099030. Layout proven by the implicit copy ctor 0x1005fa18 (sizeof 0x10c). Requires lle/UIButton.h and
// lle/UITextLabel.h.
//
// The class is whole in Rust (rust/crates/ee_ui/src/checkobj.rs, R6 ui round 12): its record (the label, the
// checked, has-text, scaled-bitmap and disabled flags) is the Rust button's, and every method forwards to it.
#ifndef LLE_UICHECKBOX_H
#define LLE_UICHECKBOX_H

#include "lle/UIButton.h"
#include "lle/UIButtonRust.h"
#include "rust/ui/checkobj.h"
#include "lle/UITextLabel.h"   // the inline dtor deletes the label


class LLE_API UICheckBox : public UIButton {
public:
    UICheckBox(unsigned long inId, const UWideString& inText, GEFont* inFont, const GERectangle& inRectangle,
               UIForm* inForm, unsigned long inIndex, unsigned long inBorderThickness, bool inScaleBitmap)
        : UIButton(inId, inForm->GetManager()->GetCheckOff(), NULL, inForm->GetManager()->GetCheckDownOff(),
               UIButtonRust::Rect(ee_ui_button_box_rect(UIButtonRust::Rect(inRectangle), inScaleBitmap)),
               inForm, inIndex, inBorderThickness)
{
    this->mControlKind = EeUiControlKind::CheckBox; this->SubCall(EeUiButtonCall::CheckInit, (intptr_t)&inText, (intptr_t)inFont, inRectangle.GetHeight(), inScaleBitmap ? 1.0f : 0.0f);
}
    bool GetIsChecked() const { return this->SubCall(EeUiButtonCall::CheckIsChecked) != 0; }
    UITextLabel* GetTextLabel() const { return (UITextLabel*)this->SubCall(EeUiButtonCall::TextLabel); }
    // Checks or unchecks the box (unless disabled), swapping its bitmaps and firing the checked or unchecked trigger
    void SetChecked(bool inChecked) { this->SubCall(EeUiButtonCall::CheckSetChecked, inChecked); }
    // Sets the label text, creating the label on first use; empty text hides the label
    void SetText(const UWideString& inText, GEFont* inFont) { this->SubCall(EeUiButtonCall::CheckSetText, (intptr_t)&inText, (intptr_t)inFont); }
    // the original's members (+0x104 mTextLabel, +0x108 mIsChecked, +0x109 mHasText, +0x10a mScaleBitmap,
    // +0x10b mIsDisabled) are the Rust button's record (checkobj.rs)
};

#endif
