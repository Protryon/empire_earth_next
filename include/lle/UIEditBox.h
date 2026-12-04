#ifndef LLE_UIEDITBOX_H
#define LLE_UIEDITBOX_H
#include <stdlib.h>
#include "rust/ui/editobj.h"
class LLE_API UIEditBox : public UIControl {
public:
    void DeleteText() { Call(EeUiEditCall::Clear); }
    GEText* GetGEText() const { return reinterpret_cast<GEText*>(Call(EeUiEditCall::Text)); }
    unsigned long GetLineCount() const { return (unsigned long)Call(EeUiEditCall::LineCount); }
    const char* GetText(unsigned long l) const { return (const char*)Call(EeUiEditCall::Line, l); }
    long GetTextAsInt(unsigned long l) const { return atoi(GetText(l)); }
    void SetCaretLocation(unsigned long i, unsigned long l) { Call(EeUiEditCall::SetCaretLocation, i, l); }
    void SetText(const UWideString& s) { Call(EeUiEditCall::SetText, (intptr_t)(const char*)s); }
    void SetText(unsigned long v) { ee_ui_edit_set_number(mRust, v); }
    void ProcessEnterKey() { KindVirt(EeUiControlSlot::ProcessEnterKey) || Call(EeUiEditCall::ProcessEnterKey); }
    intptr_t Call(EeUiEditCall c, intptr_t a = 0, intptr_t b = 0) const { return ee_ui_edit_call(mRust, c, a, b, 0, 0, UIF4()); }
    EeUiEdit* mRust;
};
#endif
