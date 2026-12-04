// C:\EEX\Low-Level Engine\User Interface\UIBitmap.h (RECONSTRUCTION). Whole in Rust (ee_ui mediaobj.rs, lle_make.rs).
#ifndef LLE_UIBITMAP_H
#define LLE_UIBITMAP_H
#include "lle/UIControl.h"
#include "rust/ui/records.h"
class LLE_API UIBitmap : public UIControl, public EeUiBitmapFields {
public:
    GEBitmap* GetBitmap() const { return static_cast<GEBitmap*>(this->mBitmap); }
};
#endif
