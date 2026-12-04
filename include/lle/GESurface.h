// C:\EEX\Low-Level Engine\Graphics Engine\GESurface.h (RECONSTRUCTION). Whole in Rust (ee_render dx7 surfobj.rs).
#ifndef LLE_GESURFACE_H
#define LLE_GESURFACE_H
#include "rust/render/gestate.h"
#include "rust/render/ge.h"
#include "rust/render/dx7.h"
#include "lle/LLEForward.h"
class GXSurface;

struct GESurfaceDescription : EeGeSurfaceDescription {
    GESurfaceDescription() { this->mNoAlpha = false; }
};

class LLE_API GESurface : public UReferenceCounter {
public:
    GESurface(GXSurface* inSurface, const GESurfaceDescription& inDescription, GEScreen* inParentScreen);
    operator GXSurface*() { return static_cast<GXSurface*>(ee_dx7sf_gx(this->mDX7)); }
    long Clear(GEColor& inColor, float inAlpha) { return ee_dx7sf_clear(this->mDX7, NULL, reinterpret_cast<const float*>(&inColor), inAlpha); }
    long Clear(GERectangle& inRectangle, GEColor& inColor, float inAlpha)
        { return ee_dx7sf_clear(this->mDX7, reinterpret_cast<const float*>(&inRectangle), reinterpret_cast<const float*>(&inColor), inAlpha); }
    unsigned long GetHeight() const { return ee_dx7sf_logical_size(this->mDX7, this->mLogicalHeight, this->mLogicalShift, true); }
    unsigned long GetWidth() const { return ee_dx7sf_logical_size(this->mDX7, this->mLogicalWidth, this->mLogicalShift, false); }
    unsigned long GetLogicalShift() const { return this->mLogicalShift; }

    EeDx7Surface* mDX7;
    ~GESurface() { ee_dx7sf_destroy(this->mDX7); }
    unsigned long mLogicalShift = 0;
    unsigned long mLogicalWidth = 0;
    unsigned long mLogicalHeight = 0;
};

#endif
