#ifndef LLE_GETEXTUREMANAGER_H
#define LLE_GETEXTUREMANAGER_H
#include <stdint.h>
#include "rust/render/ge.h"
#include "lle/UString.h"
#include "lle/LLEForward.h"
class LLE_API GETextureManager {
public:
    GETextureManager(FSPath* p) : mRust(ee_ge_game_texman_new(this, p)) {}
    ~GETextureManager() { ee_ge_texman_free(mRust); }
    URust<EeGeTextureManager> mRust;
};
#endif
