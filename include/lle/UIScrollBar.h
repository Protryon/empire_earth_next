// C:\EEX\Low-Level Engine\User Interface\UIScrollBar.h (RECONSTRUCTION). A UISlider between two UIScrollButtons
// (decrement at the top/left, increment at the bottom/right). Vtable 0x10098f0c (UIControl's 34 slots). The original's
// sizeof was 0xb0 (the implicit copy ctor 0x1005f417; the object is never copied).
//
// The class is whole in Rust (rust/crates/ee_ui/src/scrollbarobj.rs, R6 ui round 10): its state (the parts and
// which was pressed) and every method are the Rust object mRust; UIScrollBar.cpp holds the forwarders, the ctor and
// dtor and the host (the op switch, the parts' new and delete). Requires lle/UIControl.h (includes lle/UISlider.h).
#ifndef LLE_UISCROLLBAR_H
#define LLE_UISCROLLBAR_H

#include "lle/UISlider.h"
#include "rust/ui/scrollbarobj.h"
#include "rust/ui/lle_hosts.h"


// The width of a scroll bar (0x1009916c, one .rdata constant: the edit and list boxes, the scroll bar and the check
// box load it). Inferred home.
#define kScrollBarWidth 20.0f   // a #define: every user reads the one pooled literal (lle 0x1009916c, exe 0x43bff4 __real 20.0f; exe UIListBox::SetLocation 0x5ad1f2)

class LLE_API UIScrollBar : public UIControl {
public:
    // Creates a vertical (style 1) or horizontal scroll bar: a slider between two arrow buttons, in the Rust layout's
    // rectangle (made before the Rust object exists)
    // Fixed: the rectangle's size was `x + (style == 1) ? 19 : length - 1` (a precedence slip), which made it
    // 19 x (length - 1) for both styles; a horizontal bar is now (length - 1) x 19
    UIScrollBar(unsigned long inId, const GE2DPoint& inLocation, float inLength, unsigned long inStyle, UIForm* inForm,
                unsigned long inIndex, unsigned long inBorderThickness)
        : UIControl(kControlTypeScrollBar, inId, UIControl::AsRect(ee_ui_scroll_bar_layout(EeUiPoint{inLocation.GetX(), inLocation.GetY()}, inLength, inStyle).rect), inForm, inIndex, 0),
          mRust(ee_ui_scroll_bar_new(this, ee_ui_scroll_bar_host, UIF4(inLocation.GetX(), inLocation.GetY(), inLength), inStyle, inBorderThickness)) {}
    virtual ~UIScrollBar() { ee_ui_scroll_bar_free(this->mRust); }
    virtual long CopyData() { return (long)this->Call(EeUiScrollBarCall::CopyData); }
    virtual long DrawPolygons() { return (long)this->Call(EeUiScrollBarCall::DrawPolygons); }
    virtual long DrawTextA() { return (long)this->Call(EeUiScrollBarCall::DrawText); }
    const UISlider* GetSlider() const { return reinterpret_cast<const UISlider*>(this->Call(EeUiScrollBarCall::Slider)); }
    virtual bool GetTabable() const { return false; }
    void IncrementBy(long inAmount) { this->Call(EeUiScrollBarCall::IncrementBy, inAmount); }
    virtual long MouseLButtonDown() { return (long)this->Call(EeUiScrollBarCall::MouseLButtonDown); }
    virtual long MouseLButtonUp() { return (long)this->Call(EeUiScrollBarCall::MouseLButtonUp); }
    virtual long MouseMove(const GE2DPoint& inLocation) { return (long)(intptr_t)ee_ui_scroll_bar_call(this->mRust, EeUiScrollBarCall::MouseMove, 0, 0, UIF4((inLocation.GetX()), (inLocation.GetY()), 0.0f)); }
    virtual long MouseRButtonDown() { return kErrorOK; }
    virtual long MouseRButtonUp() { return kErrorOK; }
    void SetCurrentRangeValue(unsigned long inValue) { this->Call(EeUiScrollBarCall::SetCurrentRangeValue, inValue); }
    virtual void SetBgColor(const GEColor& inColor) { (intptr_t)ee_ui_scroll_bar_call(this->mRust, EeUiScrollBarCall::SetBgColor, 0, 0, UIF4((inColor.GetRed()), (inColor.GetGreen()), (inColor.GetBlue()))); }
    virtual void SetBgOpacity(float inOpacity) { (intptr_t)ee_ui_scroll_bar_call(this->mRust, EeUiScrollBarCall::SetBgOpacity, 0, 0, UIF4(inOpacity, 0.0f, 0.0f)); }
    virtual void SetLocation(const GE2DPoint& inLocation) { (intptr_t)ee_ui_scroll_bar_call(this->mRust, EeUiScrollBarCall::SetLocation, 0, 0, UIF4((inLocation.GetX()), (inLocation.GetY()), 0.0f)); }
    void SetPageSize(unsigned long inPageSize) { this->Call(EeUiScrollBarCall::SetPageSize, inPageSize); }
    void SetRange(unsigned long inMin, unsigned long inMax) { this->Call(EeUiScrollBarCall::SetRange, inMin, inMax); }
    virtual void TabbedFrom() {}
    virtual void TabbedTo() {}
    virtual long UpdateKeyboard() { return kErrorOK; }
    intptr_t Call(EeUiScrollBarCall c, intptr_t a = 0, intptr_t b = 0, float* f = NULL) const { return ee_ui_scroll_bar_call(this->mRust, c, a, b, f); }
    EeUiScrollBar* mRust;                   // the state (scrollbarobj.rs)
};

#endif
