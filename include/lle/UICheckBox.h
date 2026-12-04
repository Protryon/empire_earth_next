#ifndef LLE_UICHECKBOX_H
#define LLE_UICHECKBOX_H
#include "lle/UIControl.h"
#include "lle/UITextLabel.h"
class LLE_API UICheckBox : public UIButton {
public:
    bool GetIsChecked() const { return this->SubCall(EeUiButtonCall::CheckIsChecked) != 0; }
    UITextLabel* GetTextLabel() const { return (UITextLabel*)this->SubCall(EeUiButtonCall::TextLabel); }
    void SetChecked(bool inChecked) { this->SubCall(EeUiButtonCall::CheckSetChecked, inChecked); }
};
#endif
