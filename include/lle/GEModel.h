// C:\EEX\Low-Level Engine\Graphics Engine\GEModel.h (RECONSTRUCTION). Whole in Rust (ee_render ge modobj.rs).
#ifndef LLE_GEMODEL_H
#define LLE_GEMODEL_H
#include "rust/render/gestate.h"
#include <stdint.h>
#include "rust/base/math.h"
#include "rust/render/ge.h"
#include "lle/LLEForward.h"
class GEBoundingBox : public EeGeBoundingBox {
public:
    GEBoundingBox() : EeGeBoundingBox{{0.0f, 0.0f, 0.0f}, {1.0f, 1.0f, 1.0f}, 0.0f, 0.0f, 0.0f} { ee_ge_bbox_compute_dimensions(GERust(*this)); }
    float GetHeight() const { return this->mHeight; }
    float GetWidth() const { return this->mWidth; }
};
class LLE_API GEModel : public UReferenceCounter {
public:
    const UString& GetName() const { return *(const UString*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::Name); }
    ~GEModel() { ee_ge_mod_destroy(this->mRust); }
    URust<EeGeModel> mRust;
};
#endif
