#ifndef LLE_UITEXTLABEL_H
#define LLE_UITEXTLABEL_H
#include "lle/UIControl.h"
#include "rust/ui/labelobj.h"
class LLE_API UITextLabel : public UIControl {
public:
    void SetText(const UWideString& t) { SetText(t, true); }
    void SetText(const UWideString& t, bool r) { Call(EeUiLabelCall::SetText, (intptr_t)(const char*)t, r); }
    intptr_t Call(EeUiLabelCall c, intptr_t a = 0, intptr_t b = 0) const { return ee_ui_label_call(mRust, c, a, b, UIF4()); }
    EeUiLabel* mRust;
};
#endif
