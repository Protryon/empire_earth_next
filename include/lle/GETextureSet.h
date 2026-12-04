// C:\EEX\Low-Level Engine\Graphics Engine\GETextureSet.h (RECONSTRUCTION). A grid of textures tiled over the terrain.
#ifndef LLE_GETEXTURESET_H
#define LLE_GETEXTURESET_H
#include <vector>
#include "rust/render/ge.h"       // the grid arithmetic (ee_ge texture.rs)
#include "lle/LLEForward.h"
class LLE_API GETextureSet {
public:
    GETextureSet(unsigned long inNumTexturesInWidth, unsigned long inNumTexturesInHeight, unsigned long inTextureTileCoverage)
        { this->mRust = ee_ge_game_tset_new(inNumTexturesInWidth, inNumTexturesInHeight, inTextureTileCoverage); }
    ~GETextureSet() { ee_ge_tset_free(this->mRust); }
    URust<EeGeTextureSet> mRust;
};
#endif
