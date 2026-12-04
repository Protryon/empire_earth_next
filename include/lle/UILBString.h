#ifndef LLE_UILBSTRING_H
#define LLE_UILBSTRING_H
#include "lle/UIListBox.h"
#include "lle/GEText.h"
class LLE_API UILBString : public UIListBox<UWideString> {
public:
    GEText *mText, *mCopiedText;
};
#endif
