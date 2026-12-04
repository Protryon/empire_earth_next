#ifndef LLE_GERASTERIZER_H
#define LLE_GERASTERIZER_H
#include "rust/render/gestate.h"
#include "rust/render/ge.h"
#include "rust/render/dx7.h"
#include "lle/LLEForward.h"
#include "lle/GEText.h"
#include "lle/GESurface.h"
#include "lle/GETerrainMesh.h"
#include "GEWindow.h"
class LLE_API GEBitmap : public UReferenceCounter {
public:
    static GEBitmap* Make() { return static_cast<GEBitmap*>(ee_ge_bitmap_make()); }
    void SetColor(const GEColor& c) { ee_ge_bmp_quad(this->mRust, EeGeBmpQuadCall::SetColors, &c, &c, &c, &c); }
    URust<EeGeBitmap> mRust;
    GEBitmap() = delete;
    ~GEBitmap() = delete;
};
class LLE_API GERasterizer {
public:
    const UString& GetName() const { return *reinterpret_cast<const UString*>(ee_ge_rast_get(this->mRust, EeGeRastVal::Name)); }
    GEScreen* GetScreen(unsigned long s) const { return static_cast<GEScreen*>(ee_ge_rast_screen(this->mRust, s)->screen); }
    ~GERasterizer() { ee_dx7r_destroy_all(this, this->mRust, this->mDX7); }
    URust<EeGeRasterizer> mRust;
    EeDx7Rasterizer* mDX7 = NULL;
};
static_assert(sizeof(GERasterizer) == 2 * sizeof(void*) && offsetof(GERasterizer, mDX7) == sizeof(void*), "gamecpp rast.rs");
#endif
