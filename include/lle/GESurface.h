#ifndef LLE_GESURFACE_H
#define LLE_GESURFACE_H
#include "rust/render/gestate.h"
#include "rust/render/ge.h"
#include "rust/render/dx7.h"
#include "lle/LLEForward.h"
class GXSurface;
struct GESurfaceDescription : EeGeSurfaceDescription { GESurfaceDescription() { mNoAlpha = false; } };
class LLE_API GESurface : public UReferenceCounter {
public:
    operator GXSurface*() { return static_cast<GXSurface*>(ee_dx7sf_gx(mDX7)); }
    long Clear(GEColor& c, float a) { return ee_dx7sf_clear(mDX7, NULL, reinterpret_cast<const float*>(&c), a); }
    long Clear(GERectangle& r, GEColor& c, float a) { return ee_dx7sf_clear(mDX7, reinterpret_cast<const float*>(&r), reinterpret_cast<const float*>(&c), a); }
    unsigned long GetHeight() const { return ee_dx7sf_logical_size(mDX7, mLogicalHeight, mLogicalShift, true); }
    unsigned long GetWidth() const { return ee_dx7sf_logical_size(mDX7, mLogicalWidth, mLogicalShift, false); }
    EeDx7Surface* mDX7;
    ~GESurface() { ee_dx7sf_destroy(mDX7); }
    unsigned long mLogicalShift = 0, mLogicalWidth = 0, mLogicalHeight = 0;
};
#endif
