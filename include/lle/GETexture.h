#ifndef LLE_GETEXTURE_H
#define LLE_GETEXTURE_H
#include <stdint.h>
#include "rust/render/ge.h"
#include "lle/LLEForward.h"
class LLE_API GETexture : public UReferenceCounter {
public:
    ~GETexture() { ee_ge_tex_destroy(this->mRust); }
    URust<EeGeTexture> mRust;
};
#endif
