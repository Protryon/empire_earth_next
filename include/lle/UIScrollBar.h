// C:\EEX\Low-Level Engine\User Interface\UIScrollBar.h (RECONSTRUCTION). Whole in Rust (ee_ui scrollbarobj.rs, lle_make.rs).
#ifndef LLE_UISCROLLBAR_H
#define LLE_UISCROLLBAR_H

#include "lle/UISlider.h"
#include "rust/ui/scrollbarobj.h"

#define kScrollBarWidth 20.0f

class LLE_API UIScrollBar : public UIControl {
public:
    const UISlider* GetSlider() const { return reinterpret_cast<const UISlider*>(this->Call(EeUiScrollBarCall::Slider)); }
    intptr_t Call(EeUiScrollBarCall c, intptr_t a = 0, intptr_t b = 0, float* f = NULL) const { return ee_ui_scroll_bar_call(this->mRust, c, a, b, f); }
    EeUiScrollBar* mRust;
};

#endif
