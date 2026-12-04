#ifndef LLE_UILBSTRING_H
#define LLE_UILBSTRING_H
#include "lle/UIListBox.h"
#include "lle/GEText.h"
class LLE_API UILBString : public UIListBox<UWideString> {
public:
    UILBString(unsigned long id, const std::vector<UWideString>& d, GEFont* f, bool as, const GERectangle& r, UIForm* fm, unsigned long idx, unsigned long b, EeUiListKind k = EeUiListKind::String)
        : UIListBox<UWideString>(id, d, f->GetHeight() + 1, as, r, fm, idx, b, k),
          mText(static_cast<GEText*>(ee_ui_list_new_text(mRust, f))), mCopiedText(static_cast<GEText*>(ee_ui_list_new_text(mRust, f))) {}
    GEText* GetGEText() const { return mText; }
    GEText *mText, *mCopiedText;
};
#endif
