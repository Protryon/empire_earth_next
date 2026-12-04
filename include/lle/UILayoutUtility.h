// C:\EEX\Low-Level Engine\User Interface\UILayoutUtility.h (RECONSTRUCTION). Whole in Rust (ee_ui layout.rs).
#ifndef LLE_UILAYOUTUTILITY_H
#define LLE_UILAYOUTUTILITY_H

#include <stddef.h>
#include "rust/ui/records.h"
#include "rust/ui/layout_ffi.h"
#include "rust/ui/ids.h"

static_assert(sizeof(GERectangle) == sizeof(EeUiRect) && offsetof(GERectangle, mBottom) == offsetof(EeUiRect, bottom) &&
              offsetof(GERectangle, mLeft) == offsetof(EeUiRect, left) && offsetof(GERectangle, mRight) == offsetof(EeUiRect, right) &&
              offsetof(GERectangle, mTop) == offsetof(EeUiRect, top), "ee_ui/src/rect.rs");

class LLE_API UILayoutUtility : public EeUiLayout {
public:
    UILayoutUtility() { ee_ui_layout_init(this); }
};

#endif
