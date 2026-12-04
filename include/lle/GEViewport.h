// C:\EEX\Low-Level Engine\Graphics Engine\GEViewport.h (RECONSTRUCTION). Whole in Rust (ee_render geval viewport.rs).
#ifndef LLE_GEVIEWPORT_H
#define LLE_GEVIEWPORT_H

#include "lle/GERectangle.h"
#include "rust/render/records.h"

class GEViewport : public EeGeViewport {
public:
    GEViewport() { ee_ge_viewport_default(this); }
    ~GEViewport() {}
    GEViewport& operator=(const GEViewport& inViewport) { ee_ge_viewport_copy(this, &inViewport); return *this; }
    const GERectangle& GetViewRectangle() const { return GECpp(this->mViewRectangle); }
    float GetYClippingPlane() const { return this->mYClippingPlane; }
    void SetViewRectangle(const GERectangle& inRectangle) { ee_ge_viewport_set_view_rectangle(this, GERust(inRectangle)); }
};

#endif
