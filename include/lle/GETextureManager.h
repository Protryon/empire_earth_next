#ifndef LLE_GETEXTUREMANAGER_H
#define LLE_GETEXTUREMANAGER_H
#include <stdint.h>
#include "rust/render/ge.h"
#include "lle/UString.h"
#include "lle/LLEForward.h"
struct GETextureDescription : EeGeTextureDescription {
    GETextureDescription(unsigned long sv = 0, unsigned long ff = 0, unsigned long pd = 0, long mld = 0, bool r3d = false, bool tr = false, bool ha = false, bool cm = false, bool tp = true)
        : EeGeTextureDescription{sv, ff, pd, mld, r3d, tr, ha, cm, tp} {}
};
class LLE_API GETextureManager {
public:
    GETextureManager(FSPath* p) : mRust(ee_ge_game_texman_new(this, p)) {}
    ~GETextureManager() { ee_ge_texman_free(mRust); }
    unsigned long GetMemoryFootprint() { return ee_ge_texman_footprint(mRust); }
    GETexture* LoadTexture(const UString& n, const GETextureDescription& d) { return (GETexture*)ee_ge_texman_load(mRust, n, (const EeGeTextureDescription*)&d); }
    static long GetTexturePackLogicalShift() { return ee_ge_texpack_logical_shift(); }
    URust<EeGeTextureManager> mRust;
};
#endif
