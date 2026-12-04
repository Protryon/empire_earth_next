// C:\EEX\Low-Level Engine\User Interface\UITextLabel.h (RECONSTRUCTION). Whole in Rust (ee_ui labelobj.rs, lle_make.rs).
#ifndef LLE_UITEXTLABEL_H
#define LLE_UITEXTLABEL_H
#include "platform/PlatString.h"
#include <stdlib.h>
#include "lle/UIControl.h"
#include "lle/UIScrollBar.h"
#include "rust/ui/labelobj.h"

class LLE_API UITextLabel : public UIControl {
public:
    void AppendText(const UWideString& inText) { this->SetText(inText, false); }
    GEText* GetGEText() const { return reinterpret_cast<GEText*>(this->Call(EeUiLabelCall::Text)); }
    const UIScrollBar* GetScrollBar() const { return reinterpret_cast<const UIScrollBar*>(this->Call(EeUiLabelCall::ScrollBar)); }
    const UWideString& GetText(unsigned long inLine) const { return *reinterpret_cast<const UWideString*>(this->Call(EeUiLabelCall::Line, inLine)); }
    void SetStartingDisplayLine(unsigned long inLine) { this->Call(EeUiLabelCall::SetStartingDisplayLine, inLine); }
    void SetText(const UWideString& inText) { this->SetText(inText, true); }
    void SetText(const UWideString& inText, bool inReplace) { this->Call(EeUiLabelCall::SetText, (intptr_t)(const char*)inText, inReplace); }
    intptr_t Call(EeUiLabelCall c, intptr_t a = 0, intptr_t b = 0, float f0 = 0.0f, float f1 = 0.0f, float f2 = 0.0f, float f3 = 0.0f) const { return ee_ui_label_call(this->mRust, c, a, b, UIF4(f0, f1, f2, f3)); }
    EeUiLabel* mRust;
};

#endif
