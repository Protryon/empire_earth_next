// C:\EEX\Low-Level Engine\User Interface\UIRadioButton.h (RECONSTRUCTION). Whole in Rust (ee_ui checkobj.rs, lle_make.rs).
#ifndef LLE_UIRADIOBUTTON_H
#define LLE_UIRADIOBUTTON_H
#include "lle/UIButton.h"
#include "lle/UITextLabel.h"
class LLE_API UIRadioButton : public UIButton {
public:
    void Check() { this->KindVirt(EeUiControlSlot::Check) || this->SubCall(EeUiButtonCall::RadioCheck); }
    bool GetIsChecked() const { return this->SubCall(EeUiButtonCall::RadioIsChecked) != 0; }
    UITextLabel* GetTextLabel() const { return (UITextLabel*)this->SubCall(EeUiButtonCall::TextLabel); }
    void UnCheck() { this->KindVirt(EeUiControlSlot::UnCheck) || this->SubCall(EeUiButtonCall::RadioUnCheck); }
};
#endif
