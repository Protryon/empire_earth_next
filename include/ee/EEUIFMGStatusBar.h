// C:\EEX\Empire Earth\User Interface Thread\EEUIFMGStatusBar.h (RECONSTRUCTION; file name inferred).
// An improvement button drawn as an icon, a status bar and two value labels (RTTI EEUIFMGStatusBar > EEUIBUpgrade;
// vtable 0x44acc4, no new slots; EEUIFMGStatusBar.cpp 0x2691b2..0x269ca8). Members past EEUIBUpgrade (sizeof 0x130)
// from the ctor 0x2691b2 (ESVERIFY names mBar, mValue) and the dtor 0x269808; other names are provisional. Requires
// ee/EEUIBUpgrade.h.
#ifndef EE_EEUIFMGSTATUSBAR_H
#define EE_EEUIFMGSTATUSBAR_H

#include "ee/EEUIBUpgrade.h"
#include "lle/UITextLabel.h"
#include "rust/game/records.h"

class EEUIFMGStatusBar : public EEUIBUpgrade, public EeScreensStatusBarFields {
public:
    // 0x2691b2: args3..5 unread; arg3 actual layout address, pointer-vs-reference spelling inferred
    // Creates an improvement button drawn as an icon, a green status bar and two value labels (and a queued count),
    // laid out for the main game or the scenario editor (status_bar_calls.rs)
    EEUIFMGStatusBar(unsigned long inId, unsigned long inIndex, UILayoutUtility* inLayout, unsigned long inScreenWidth,
                     unsigned long inScreenHeight, const GERectangle& inRectangle, UIForm* inForm, bool inScenarioEditor,
                     bool inEnabled, bool inArg10)
        : EEUIBUpgrade(inId, inRectangle.GetTopLeft(), (unsigned long)inRectangle.GetWidth(),
                       (unsigned long)inRectangle.GetHeight(), inForm, inIndex, inScenarioEditor, inScenarioEditor == true,
                       EE_SCREENS_UPK_STATUS_BAR),
          EeScreensStatusBarFields{NULL, NULL, NULL, NULL, NULL, NULL, NULL, false, false, false, inEnabled}
    {
        ee_screens_sba_construct((uintptr_t)this, (uintptr_t)&inRectangle, (uintptr_t)inForm, inScenarioEditor, inArg10);
    }
    // Destroys the status bar button and its parts
    virtual ~EEUIFMGStatusBar() { ee_screens_sba_destroy((uintptr_t)this); }
    // CopyData (+0x14 0x269896: the parts and the queued count), DrawPolygons (+0x18: the face when enabled, the icon,
    // the bar, the labels), DrawTextA (+0x1c) and the presses and drag (+0x34..+0x48: inside an enabled button the icon
    // nudged down-right as pressed, back on the release, following the mouse while captured): the kind's
    // (EEUIBUpgrade's overrides; ee_screens status_bar_calls.rs, upgrade.rs bar_mouse)
    // (SetIconBitmap 0x26c42a is Rust's: ee_screens status_box_calls.rs set_icon_bitmap)
    // inline: the value labels' first lines (out of line after their first user, EEUIFMGStatusBox::Fn26CBE1:
    // 0x26dac9 / 0x26dad8, in this order) (provisional names)
    const UWideString& GetValueText() const { return static_cast<UITextLabel*>(this->mValue)->GetText(0); }
    const UWideString& GetValue2Text() const { return static_cast<UITextLabel*>(this->mValue2)->GetText(0); }
};

#endif
