#ifndef LLE_UICOMBOBOX_H
#define LLE_UICOMBOBOX_H
#include "rust/ui/comboobj.h"
#include "lle/UILBString.h"
class LLE_API UIComboBox : public UIControl {
public:
    intptr_t Call(EeUiComboCall c, intptr_t a = 0, intptr_t b = 0, float* f = NULL) const { return ee_ui_combo_call(mRust, c, a, b, f); }
    long GetCurrentSelection(unsigned long& s) const { return ee_ui_combo_current_selection(mRust, &s); }
    GEText* GetGEText() const { return static_cast<GEText*>(ee_ui_combo_ge_text(mRust)); }
    const UILBString* GetListBox() const { return reinterpret_cast<const UILBString*>(Call(EeUiComboCall::Part, 2)); }
    UITextLabel* GetTextLabel() const { return reinterpret_cast<UITextLabel*>(Call(EeUiComboCall::Part, 4)); }
    void ChangeSelection() { KindVirt(EeUiControlSlot::ChangeSelection) || Call(EeUiComboCall::ChangeSelection); }
    unsigned long GetSelectionIndex() const { return (unsigned long)Call(EeUiComboCall::Selection); }
    EeUiCombo* mRust;
};
#endif
