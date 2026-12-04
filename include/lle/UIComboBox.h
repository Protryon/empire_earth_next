// C:\EEX\Low-Level Engine\User Interface\UIComboBox.h (RECONSTRUCTION). Whole in Rust (ee_ui comboobj.rs, lle_make.rs).
#ifndef LLE_UICOMBOBOX_H
#define LLE_UICOMBOBOX_H
#include "rust/ui/comboobj.h"
#include "lle/UILBString.h"
class LLE_API UIComboBox : public UIControl {
public:
    intptr_t Call(EeUiComboCall inCall, intptr_t a = 0, intptr_t b = 0, float* f = NULL) const { return ee_ui_combo_call(this->mRust, inCall, a, b, f); }
    UIControl* PartOf(int inPart) const { return reinterpret_cast<UIControl*>(this->Call(EeUiComboCall::Part, inPart)); }
    long GetCurrentSelection(unsigned long& outSelection) const { return ee_ui_combo_current_selection(this->mRust, &outSelection); }
    GEText* GetGEText() const { return static_cast<GEText*>(ee_ui_combo_ge_text(this->mRust)); }
    const UILBString* GetListBox() const { return this->GetList(); }
    UITextLabel* GetTextLabel() const { return reinterpret_cast<UITextLabel*>(this->PartOf(4)); }
    void ChangeSelection() { this->KindVirt(EeUiControlSlot::ChangeSelection) || this->Call(EeUiComboCall::ChangeSelection); }
    UILBString* GetList() const { return reinterpret_cast<UILBString*>(this->PartOf(2)); }
    unsigned long GetSelectionIndex() const { return (unsigned long)this->Call(EeUiComboCall::Selection); }
    EeUiCombo* mRust;
};
#endif
