// C:\EEX\Low-Level Engine\User Interface\UISlider.h (RECONSTRUCTION). Whole in Rust (ee_ui sliderobj.rs, lle_make.rs).
#ifndef LLE_UISLIDER_H
#define LLE_UISLIDER_H

#include "lle/GETextureCoordinate.h"
#include "lle/GEBitmap.h"
#include "rust/ui/sliderobj.h"

class LLE_API UISlider : public UIControl {
public:
    long GetCurrentRangeValue() const { return (long)this->Call(EeUiSliderCall::CurrentRangeValue); }
    long GetMaxRange() const { return (long)this->Call(EeUiSliderCall::MaxRange); }
    intptr_t Call(EeUiSliderCall c, intptr_t a = 0, intptr_t b = 0, float* f = NULL) const { return ee_ui_slider_call(this->mRust, c, a, b, f); }
    EeUiSlider* mRust;
};

#endif
