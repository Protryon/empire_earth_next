#ifndef LLE_GERASTERIZER_H
#define LLE_GERASTERIZER_H
#include "rust/render/gestate.h"
#include "rust/render/ge.h"
#include "rust/render/dx7.h"
#include "lle/LLEForward.h"
#include "lle/GEText.h"
#include "lle/GETerrainMesh.h"
#include "GEWindow.h"
class LLE_API GERasterizer {
public:
    GEScreen* GetScreen(unsigned long s) const { return static_cast<GEScreen*>(ee_ge_rast_screen(this->mRust, s)->screen); }
    ~GERasterizer() { ee_dx7r_destroy_all(this, this->mRust, this->mDX7); }
    URust<EeGeRasterizer> mRust;
    EeDx7Rasterizer* mDX7 = NULL;
};
static_assert(sizeof(GERasterizer) == 2 * sizeof(void*) && offsetof(GERasterizer, mDX7) == sizeof(void*), "gamecpp rast.rs");
#endif
