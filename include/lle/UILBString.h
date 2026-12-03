// C:\EEX\Low-Level Engine\User Interface\UILBString.h (RECONSTRUCTION). A UIListBox<UWideString> that draws its lines
// with a GEText (the combo box's drop-down list, control type 5). The inline members (ctor, dtor, CopyData) and the
// implicit copy members are emitted first by UIComboBox.cpp (0x10060f64..); DrawTextA and UpdateTranslatedKey (the
// original's UILBString.cpp) are Rust's (listobj.rs). Vtable 0x100992cc. sizeof 0x13c (UIComboBox's operator new).
// No overrides since LLE/UI round 9: its CopyData, DrawTextA and UpdateTranslatedKey are the string kinds'
// (EeUiListKind::String and the game's string lists: listobj.rs `virt`).
// Requires lle/UIListBox.h, lle/GEText.h, lle/GEFont.h.
#ifndef LLE_UILBSTRING_H
#define LLE_UILBSTRING_H
#include "lle/UIListBox.h"
#include "lle/GEText.h"

class LLE_API UILBString : public UIListBox<UWideString> {
public:
    UILBString(unsigned long inId, const std::vector<UWideString>& inData, GEFont* inFont, bool inAutoSelect,
               const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex, unsigned long inBorderThickness,
               EeUiListKind inKind = EeUiListKind::String)
        : UIListBox<UWideString>(inId, inData, inFont->GetHeight() + 1, inAutoSelect, inRectangle, inForm, inIndex,
                                 inBorderThickness, inKind),
          mText(static_cast<GEText*>(ee_ui_list_new_text(this->mRust, inFont))),
          mCopiedText(static_cast<GEText*>(ee_ui_list_new_text(this->mRust, inFont))) {}
    GEText* GetGEText() const { return this->mText; }  // ICF-folded (0x1005966a)
    GEText* mText;                          // +0x134
    GEText* mCopiedText;                    // +0x138 drawing
};

#endif
