// UIEntity, UIF4, UIObjHost, and UI host shim macros/headers.
#ifndef LLE_UIOBJHOST_H
#define LLE_UIOBJHOST_H
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include <string>
#include "lle/LLEForward.h"
#include "lle/UString.h"
#include "lle/UWideString.h"
#include "lle/GE2DPoint.h"
#include "lle/GEColor.h"
#include "lle/GERectangle.h"
#include "rust/ui/records.h"
#include "rust/ui/rect.h"
#include "rust/ui/lle_bg_edit.h"
#include "rust/ui/lle_combo.h"
#include "rust/ui/lle_control.h"
#include "rust/ui/lle_form.h"
#include "rust/ui/lle_manager.h"
#include "rust/ui/lle_table.h"
struct UIDbDataForms;
class LLE_API UIEntity {
public:
    UIEntity(const UIEntity&) = delete;
    UIEntity& operator=(const UIEntity&) = delete;
    UIEntity(unsigned long inType) { this->mType = inType; }
    unsigned long mType;
};
struct UIF4 {
    UIF4(float a = 0.0f, float b = 0.0f, float c = 0.0f, float d = 0.0f) : f{a, b, c, d} {}
    UIF4(const GEColor& c) : f{c.GetRed(), c.GetGreen(), c.GetBlue(), 0.0f} {}
    UIF4(const GERectangle& r) : f{r.mBottom, r.mLeft, r.mRight, r.mTop} {}
    operator float*() { return this->f; }
    float f[4];
};
struct UIObjHost {
    static GERectangle Rect(const float* f) { return GERectangle(f[1], f[3], f[2], f[0]); }
};
struct EeUiShimText {
    const uint8_t* ptr;
    size_t len;
};
#define EE_UI_CASE(name) extern "C" intptr_t ee_uicpp_##name(void* inObj, intptr_t a, intptr_t b, intptr_t c, intptr_t d, float* f)
#define EE_UI_VOID(name) extern "C" void ee_uicpp_##name(void* inObj, intptr_t a, intptr_t b, intptr_t c, intptr_t d, float* f)
#endif
