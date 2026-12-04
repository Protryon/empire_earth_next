#ifndef LLE_UIRADIOBUTTON_H
#define LLE_UIRADIOBUTTON_H
#include "lle/UIControl.h"
#include "lle/UITextLabel.h"
class LLE_API UIRadioButton : public UIButton {
public:
    void Check() { this->KindVirt(EeUiControlSlot::Check) || this->SubCall(EeUiButtonCall::RadioCheck); }
    bool GetIsChecked() const { return this->SubCall(EeUiButtonCall::RadioIsChecked) != 0; }
    UITextLabel* GetTextLabel() const { return (UITextLabel*)this->SubCall(EeUiButtonCall::TextLabel); }
};
class LLE_API UICheckBox : public UIButton {
public:
    bool GetIsChecked() const { return this->SubCall(EeUiButtonCall::CheckIsChecked) != 0; }
    void SetChecked(bool v) { this->SubCall(EeUiButtonCall::CheckSetChecked, v); }
};
#endif
