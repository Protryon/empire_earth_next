// C:\EEX\Low-Level Engine\Graphics Engine\GEBitmap.h (RECONSTRUCTION). A textured quad: four vertices in a
// rasterizer vertex array, one texture per screen. GEBitmap.cpp 0x1000f3a4..0x1000105c.
//
// port (R4.3, ninth part): the bitmap is a whole Rust object (ee_ge bmpobj.rs): its location, frame size, rotation,
// scales, vertex array and textures with every method. The class's only member is that object; every member below
// forwards to it (inline since the HUD 2D lane, round 1), and GEBitmap.cpp keeps the host (GEVertexHost: its calls on
// other objects).
// The original's exe view expanded GetHeight, GetWidth and SetRotation inline (reading +0x18..+0x28): one inline
// forwarder serves both views now.
#ifndef LLE_GEBITMAP_H
#define LLE_GEBITMAP_H

#include <stdint.h>
#include "rust/base/math.h"   // the bitmap (ee_ge bmpobj.rs), its host's EeGeBmpOp
#include "rust/render/ge.h"

#include "lle/LLEForward.h"

class LLE_API GEBitmap : public UReferenceCounter {   // sizeof 0x30 (vector deleting dtor 0xf923)
public:
    // `GEBitmap::Make()` (LLE/UI round 13: Rust-made, cppobj.rs `made`; white, unscaled, one texture slot per screen,
    // one reference). Its last Dereference frees it in Rust (its kind's deletion): no C++ constructor or destructor.
    static GEBitmap* Make() { return static_cast<GEBitmap*>(ee_ge_bitmap_make()); }
    void ComputeStretchedCoordsAndScale(const GERectangle& inTextureRectangle, const GERectangle& inSourceRectangle,
                                        const GERectangle& inDestinationRectangle, unsigned long inScreen)
        { ee_ge_bmp_stretch(this->mRust, R(inTextureRectangle), R(inSourceRectangle), R(inDestinationRectangle), inScreen); }
    void GetColorPerVertex(GEColor& outTopLeft, GEColor& outTopRight, GEColor& outBottomRight,
                           GEColor& outBottomLeft) const
        { ee_ge_bmp_quad(this->mRust, EeGeBmpQuadCall::Colors, &outTopLeft, &outTopRight, &outBottomRight, &outBottomLeft); }
    float GetHeight() const { return ee_ge_bmp_getf(this->mRust, EeGeBmpFloat::Height); }
    GETexture* GetTexture(unsigned long inScreen) const { return (GETexture*)ee_ge_bmp_texture(this->mRust, inScreen); }
    float GetWidth() const { return ee_ge_bmp_getf(this->mRust, EeGeBmpFloat::Width); }
    void SetColor(const GEColor& inColor)
        { ee_ge_bmp_quad(this->mRust, EeGeBmpQuadCall::SetColors, &inColor, &inColor, &inColor, &inColor); }
    void SetTexture(GETexture* inTexture, unsigned long inScreen) { ee_ge_bmp_set_texture(this->mRust, inTexture, inScreen); }
    EeGeBitmap* GetRust() const { return this->mRust; }
    static const EeGeRectangle* R(const GERectangle& inRectangle) { return reinterpret_cast<const EeGeRectangle*>(&inRectangle); }
    // (ComputeRotation 0x1000fbb9 is the Rust object's; the calls on other objects are GEVertexHost's, lle/GELine.h)

    URust<EeGeBitmap> mRust;                      // the bitmap (ee_ge bmpobj.rs)

    GEBitmap() = delete;
    ~GEBitmap() = delete;
};

#endif
