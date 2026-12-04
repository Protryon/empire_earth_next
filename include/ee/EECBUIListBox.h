// EECBUIListBox.h
#ifndef EE_EECBUILISTBOX_H
#define EE_EECBUILISTBOX_H
#include <stdint.h>
#include "ee/EECivUpgrade.h"
#include "rust/game/screens.h"
#include "lle/UILBString.h"
class EECBUIListBox : public UILBString {
public:
    EECBUIListBox(UIControlsTable& inTable, unsigned long inId, std::vector<UWideString>& inData, GEFont* inFont,
                  const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex,
                  unsigned long inBorderThickness, bool inIsTabable)
        : UILBString(inId, inData, inFont, true, inRectangle, inForm, inIndex, inBorderThickness,
                     EeUiListKind::CivBuilder)
    {
        ee_screens_cbb_construct((uintptr_t)&inTable, (uintptr_t)static_cast<UIControl*>(this), inIsTabable);
    }
    void ResetSelection() { this->Call(UIListBoxCall::ChangeSelectionIndex, 0, 0); }
};
#endif
