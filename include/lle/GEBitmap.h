// C:\EEX\Low-Level Engine\Graphics Engine\GEBitmap.h (RECONSTRUCTION). A textured quad: four vertices in a
#ifndef LLE_GEBITMAP_H
#define LLE_GEBITMAP_H
#include <stdint.h>
#include "rust/base/math.h"   // the bitmap (ee_ge bmpobj.rs), its host's EeGeBmpOp
#include "rust/render/ge.h"
#include "lle/LLEForward.h"
class LLE_API GEBitmap : public UReferenceCounter {   // sizeof 0x30 (vector deleting dtor 0xf923)
public:
    static GEBitmap* Make() { return static_cast<GEBitmap*>(ee_ge_bitmap_make()); }
    void GetColorPerVertex(GEColor& outTopLeft, GEColor& outTopRight, GEColor& outBottomRight,
                           GEColor& outBottomLeft) const
        { ee_ge_bmp_quad(this->mRust, EeGeBmpQuadCall::Colors, &outTopLeft, &outTopRight, &outBottomRight, &outBottomLeft); }
    GETexture* GetTexture(unsigned long inScreen) const { return (GETexture*)ee_ge_bmp_texture(this->mRust, inScreen); }
    void SetColor(const GEColor& inColor)
        { ee_ge_bmp_quad(this->mRust, EeGeBmpQuadCall::SetColors, &inColor, &inColor, &inColor, &inColor); }
    void SetTexture(GETexture* inTexture, unsigned long inScreen) { ee_ge_bmp_set_texture(this->mRust, inTexture, inScreen); }
    EeGeBitmap* GetRust() const { return this->mRust; }
    URust<EeGeBitmap> mRust;                      // the bitmap (ee_ge bmpobj.rs)
    GEBitmap() = delete;
    ~GEBitmap() = delete;
};
#endif
