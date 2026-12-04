#ifndef LLE_UITEXTLABEL_H
#define LLE_UITEXTLABEL_H
#include "lle/UIControl.h"
#include "rust/ui/labelobj.h"
#include "rust/ui/scrollbarobj.h"
#include "rust/ui/sliderobj.h"
class LLE_API UISlider : public UIControl {
public:
    long GetCurrentRangeValue() const { return (long)ee_ui_slider_call(mRust, EeUiSliderCall::CurrentRangeValue, 0, 0, NULL); }
    long GetMaxRange() const { return (long)ee_ui_slider_call(mRust, EeUiSliderCall::MaxRange, 0, 0, NULL); }
    EeUiSlider* mRust;
};
class LLE_API UIScrollBar : public UIControl {
public:
    const UISlider* GetSlider() const { return reinterpret_cast<const UISlider*>(ee_ui_scroll_bar_call(mRust, EeUiScrollBarCall::Slider, 0, 0, NULL)); }
    EeUiScrollBar* mRust;
};
class LLE_API UITextLabel : public UIControl {
public:
    void AppendText(const UWideString& t) { SetText(t, false); }
    GEText* GetGEText() const { return reinterpret_cast<GEText*>(Call(EeUiLabelCall::Text)); }
    const UIScrollBar* GetScrollBar() const { return reinterpret_cast<const UIScrollBar*>(Call(EeUiLabelCall::ScrollBar)); }
    const UWideString& GetText(unsigned long l) const { return *reinterpret_cast<const UWideString*>(Call(EeUiLabelCall::Line, l)); }
    void SetStartingDisplayLine(unsigned long l) { Call(EeUiLabelCall::SetStartingDisplayLine, l); }
    void SetText(const UWideString& t) { SetText(t, true); }
    void SetText(const UWideString& t, bool r) { Call(EeUiLabelCall::SetText, (intptr_t)(const char*)t, r); }
    intptr_t Call(EeUiLabelCall c, intptr_t a = 0, intptr_t b = 0) const { return ee_ui_label_call(mRust, c, a, b, UIF4()); }
    EeUiLabel* mRust;
};
#endif
