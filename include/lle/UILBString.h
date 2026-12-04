// C:\EEX\Low-Level Engine\User Interface\UILBString.h (RECONSTRUCTION). A UIListBox<UWideString> that draws its lines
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
