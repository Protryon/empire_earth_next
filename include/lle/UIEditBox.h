// C:\EEX\Low-Level Engine\User Interface\UIEditBox.h (RECONSTRUCTION). Whole in Rust (ee_ui editobj.rs, lle_make.rs).
#ifndef LLE_UIEDITBOX_H
#define LLE_UIEDITBOX_H
#include "platform/PlatString.h"
#include <stdlib.h>
#include <vector>
#include "rust/ui/editobj.h"
class LLE_API UIEditBox : public UIControl {
public:
    void DeleteText() { this->Call(EeUiEditCall::Clear); }
    GEText* GetGEText() const { return reinterpret_cast<GEText*>(this->Call(EeUiEditCall::Text)); }
    unsigned long GetLineCount() const { return (unsigned long)this->Call(EeUiEditCall::LineCount); }
    const char* GetText(unsigned long inLine) const { return (const char*)this->Call(EeUiEditCall::Line, inLine); }
    long GetTextAsInt(unsigned long inLine) const { return atoi(this->GetText(inLine)); }
    void SetCaretLocation(unsigned long inIndex, unsigned long inLine) { this->Call(EeUiEditCall::SetCaretLocation, inIndex, inLine); }
    void SetText(const UWideString& inString) { this->Call(EeUiEditCall::SetText, (intptr_t)(const char*)inString); }
    void SetText(unsigned long inValue) { ee_ui_edit_set_number(this->mRust, inValue); }
    void ProcessEnterKey() { this->KindVirt(EeUiControlSlot::ProcessEnterKey) || this->Call(EeUiEditCall::ProcessEnterKey); }
    intptr_t Call(EeUiEditCall c, intptr_t a = 0, intptr_t b = 0, intptr_t cc = 0, intptr_t d = 0, float f0 = 0.0f, float f1 = 0.0f, float f2 = 0.0f) const { return ee_ui_edit_call(this->mRust, c, a, b, cc, d, UIF4(f0, f1, f2)); }
    EeUiEdit* mRust;
};
#endif
