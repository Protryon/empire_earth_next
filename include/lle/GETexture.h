// C:\EEX\Low-Level Engine\Graphics Engine\GETexture.h (RECONSTRUCTION). Whole in Rust (ee_render ge texobj_tex.rs).
#ifndef LLE_GETEXTURE_H
#define LLE_GETEXTURE_H

#include <stdint.h>
#include "rust/base/png.h"
#include "rust/render/ge.h"
#include "lle/LLEForward.h"

class LLE_API GETexture : public UReferenceCounter {
public:
    unsigned long GetHeight() const { return this->GetSurface()->GetHeight(); }
    unsigned long GetWidth() const { return this->GetSurface()->GetWidth(); }
    GESurface* GetSurface() const { return (GESurface*)ee_ge_tex_get(this->mRust, EeGeTexVal::Surface); }
    void Dereference() { ee_ge_tex_dereference(this->mRust); }
    ~GETexture() { ee_ge_tex_destroy(this->mRust); }
    GETexture(GETextureManager* inManager) : UReferenceCounter(URefKind<GETexture>(EeRefKind::GeTexture)) { this->mRust = ee_ge_tex_new(&GETexture::Host, this, inManager); }
    GETexture(GESurface* inSurface, GETextureManager* inManager) : UReferenceCounter(URefKind<GETexture>(EeRefKind::GeTexture)) { this->mRust = ee_ge_tex_new_on_surface(&GETexture::Host, this, inManager, inSurface); }
    static intptr_t Host(void* inOwner, EeGeTexOp inOp, void* inObj, intptr_t a, intptr_t b, intptr_t c);

    URust<EeGeTexture> mRust;
};

#endif
