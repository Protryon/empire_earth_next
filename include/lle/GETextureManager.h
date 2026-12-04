// C:\EEX\Low-Level Engine\Graphics Engine\GETextureManager.h (RECONSTRUCTION). Whole in Rust (ee_render ge texobj.rs).
#ifndef LLE_GETEXTUREMANAGER_H
#define LLE_GETEXTUREMANAGER_H

#include <map>
#include <stdint.h>
#include "rust/render/ge.h"
#include "lle/UString.h"
#include "lle/LLEForward.h"

struct GETextureDescription : EeGeTextureDescription {
    GETextureDescription(unsigned long inSurfaceVolatility = 0, unsigned long inFrameFormat = 0, unsigned long inPixelDepth = 0,
                         long inNumMipLevelsToDrop = 0, bool inIs3DRenderable = false, bool inIsTransparencyEnabled = false,
                         bool inHasAlpha = false, bool inCreateMIPMaps = false, bool inUseTexturePack = true)
        : EeGeTextureDescription{inSurfaceVolatility, inFrameFormat, inPixelDepth, inNumMipLevelsToDrop, inIs3DRenderable,
                                 inIsTransparencyEnabled, inHasAlpha, inCreateMIPMaps, inUseTexturePack} {}
};

class LLE_API GETextureManager {
public:
    GETextureManager(FSPath* inTexturePath) { this->mRust = ee_ge_texman_new(&GETextureManager::Host, this, inTexturePath); }
    ~GETextureManager() { ee_ge_texman_free(this->mRust); }
    unsigned long GetMemoryFootprint() { return ee_ge_texman_footprint(this->mRust); }
    GETexture* LoadTexture(const UString& inName, const GETextureDescription& inDescription)
    {
        return (GETexture*)ee_ge_texman_load(this->mRust, inName, (const EeGeTextureDescription*)&inDescription);
    }
    long RefreshAllTextures() { return ee_ge_texman_refresh_all(this->mRust); }
    long RemoveAllTextures() { return ee_ge_texman_remove_all(this->mRust); }
    static long GetTexturePackLogicalShift() { return ee_ge_texpack_logical_shift(); }
    static intptr_t Host(void* inOwner, EeGeManOp inOp, void* inObj, intptr_t a, intptr_t b, intptr_t c);

    URust<EeGeTextureManager> mRust;
};

#endif
