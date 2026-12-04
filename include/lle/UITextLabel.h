#ifndef LLE_UITEXTLABEL_H
#define LLE_UITEXTLABEL_H
#include "lle/UIControl.h"
#include "rust/ui/labelobj.h"
class LLE_API UITextLabel : public UIControl {
public:
    void SetText(const UWideString& t) { ee_ui_label_call(mRust, EeUiLabelCall::SetText, (intptr_t)(const char*)t, 1, UIF4()); }
    EeUiLabel* mRust;
};
#endif
