// C:\EEX\Low-Level Engine\User Interface\UIBackground.h (RECONSTRUCTION). Abstract base of a form's background
// pieces. Vtable 0x10098a4c: Close, Open, RelayoutBackground, then three pure slots named from
// UIBFull/UIBitmapBackground. The original's sizeof was 0x44 (??_E stride). Requires lle/UILayoutUtility.h.
//
// The backgrounds are whole in Rust (rust/crates/ee_ui/src/bgobj.rs, R6 ui round 20): the members of every
// background class are EeUiBackgroundFields, this class's protected base (the field names the members'; the game's
// subclasses read mRectangle in place); every method forwards to Rust (UIBackground.cpp), which calls out through
// UIBackgroundHost::Op. The family has no vtable (LLE/UI round 10): each class is a kind (the record's mKind, set by
// its constructor) and the once-virtual members (Open, LoadBackground, DrawBackground, UnloadBackground and the
// destructors' releases) are one Rust match (bgobj.rs Bg::virt; the game's kinds registered by ee_game). The
// subclasses add no member that needs destroying: delete through UIBackground* frees any of them.
#ifndef LLE_UIBACKGROUND_H
#define LLE_UIBACKGROUND_H

#include "rust/ui/records.h"
#include "rust/ui/bgobj.h"
#include "lle/UILayoutUtility.h"
#include "lle/UIObjHost.h"
#include "lle/UIShims.h"


// winspool.h maps GetForm to GetFormA; the export is ?GetForm@UIBackground@@
#ifdef GetForm
#undef GetForm
#endif

class LLE_API UIBackground : public EeUiBackgroundFields {
public:
    UIBackground(unsigned long inBackgroundID, const UILayoutUtility& inLayout, UIForm* inForm,
                 unsigned long inDrawPriority, bool inVisible) {
    ee_ui_bg_init(this, static_cast<EeUiBackgroundFields*>(this), ee_ui_background_host, inBackgroundID,
                  reinterpret_cast<const EeUiLayout*>(&inLayout), inForm, inDrawPriority, inVisible, this);
}
    UIBackground(const UIBackground&) = delete;
    UIBackground& operator=(const UIBackground&) = delete;
    ~UIBackground() { this->Virtual(EeUiBgSlot::Release); ee_ui_bg_free(this); }
    void Close() { this->Call(EeUiBgCall::Close); }                   // (once slot 0x04)
    void Open() { this->Virtual(EeUiBgSlot::Open); }
    long LoadBackground() { return (long)this->Virtual(EeUiBgSlot::Load); }      // (once slot 0x10)
    long DrawBackground(const GERectangle& inRectangle) { return (long)ee_ui_bg_virtual(this, EeUiBgSlot::Draw, UIF4(inRectangle)); }
    long UnloadBackground() { return (long)this->Virtual(EeUiBgSlot::Unload); }  // (once slot 0x18)
    intptr_t Virtual(EeUiBgSlot inSlot) { return ee_ui_bg_virtual(this, inSlot, NULL); }
    unsigned long GetBackgroundID() const { return this->mBackgroundID; }
    unsigned long GetDrawPriority() const { return this->mDrawPriority; }
    UIForm* GetForm() { return static_cast<UIForm*>(this->mForm); }
    bool GetIsVisible() const { return this->mIsVisible; }
    const GERectangle& GetRectangle() const { return *reinterpret_cast<const GERectangle*>(&this->mRectangle); }
    void SetRectangle(const GERectangle& inRectangle) { this->CallRect(EeUiBgCall::SetRectangle, inRectangle); }
    void SetVisibility(bool inVisible) { this->Call(EeUiBgCall::SetVisibility, inVisible); }
    intptr_t Call(EeUiBgCall inCall, intptr_t a = 0, intptr_t b = 0, float* f = NULL) { return ee_ui_bg_call(this, inCall, a, b, f); }
    intptr_t CallRect(EeUiBgCall inCall, const GERectangle& inRectangle) { return ee_ui_bg_call(this, inCall, 0, 0, UIF4(inRectangle)); }
};

#endif
