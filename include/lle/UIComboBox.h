#ifndef LLE_UICOMBOBOX_H
#define LLE_UICOMBOBOX_H
#include "rust/ui/comboobj.h"
#include "lle/UILBString.h"
class LLE_API UIComboBox : public UIControl {
public:
    intptr_t Call(EeUiComboCall c, intptr_t a = 0, intptr_t b = 0, float* f = NULL) const { return ee_ui_combo_call(mRust, c, a, b, f); }
    long GetCurrentSelection(unsigned long& s) const { return ee_ui_combo_current_selection(mRust, &s); }
    const UILBString* GetListBox() const { return reinterpret_cast<const UILBString*>(Call(EeUiComboCall::Part, 2)); }
    EeUiCombo* mRust;
};
#endif
