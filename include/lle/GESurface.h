// C:\EEX\Low-Level Engine\Graphics Engine\GESurface.h (RECONSTRUCTION). Abstract in the original (the renderer plug-ins
// implemented it: DX7HRDisplay DX7Surface, vtable 0x104c4); the game links one renderer, so it is DX7Surface itself.
#ifndef LLE_GESURFACE_H
#define LLE_GESURFACE_H
#include "rust/render/gestate.h"
#include "rust/render/ge.h"
#include "rust/render/dx7.h"

#include "lle/LLEForward.h"
class GXSurface;
struct HDC__;

// How a surface is created (GEScreen::CreateSurface). Fields from GETextureManager::LoadTexture/RefreshAllTextures
// (0x33cd4, 0x341d9), which fill it from a GETextureDescription or from an existing surface's getters, and from
// GETexture::Load (0x32ec4: type, size, mip levels). Names are provisional; sizeof 0x24 (copied with rep movsd 9).
struct GESurfaceDescription : EeGeSurfaceDescription {   // the record is Rust's (ee_render ge texobj.rs)
    GESurfaceDescription() { this->mNoAlpha = false; }  // the only store before the fields are filled in
};

// The game's one surface (LLE round 13: DX7Surface folded in, its virtuals gone): every member is one call of the Rust
// object (rust/crates/ee_render/src/dx7/surfobj.rs: the description, the attached surfaces, the transparency colour,
// the GX surface, the lock state; the model store gate's are memory surfaces: ee_render dx7 surfstore.rs); the class
// keeps the reference count and the logical-size members.
class LLE_API GESurface : public UReferenceCounter {   // sizeof 8 (vector deleting dtor 0xdf58)
public:
    // Wraps a GX surface with its description and parent screen, unlocked and with no attachments (DX7Surface's ctor
    // 0x1000eced; DX7Rasterizer.cpp: the host is there)
    GESurface(GXSurface* inSurface, const GESurfaceDescription& inDescription, GEScreen* inParentScreen);
    operator GXSurface*() { return static_cast<GXSurface*>(ee_dx7sf_gx(this->mDX7)); }

    long Clear(GEColor& inColor, float inAlpha) { return ee_dx7sf_clear(this->mDX7, NULL, reinterpret_cast<const float*>(&inColor), inAlpha); }
    long Clear(GERectangle& inRectangle, GEColor& inColor, float inAlpha)
        { return ee_dx7sf_clear(this->mDX7, reinterpret_cast<const float*>(&inRectangle), reinterpret_cast<const float*>(&inColor), inAlpha); }
    GESurface* GetAttachedSurface(unsigned long inIndex) { return static_cast<GESurface*>(ee_dx7sf_attached(this->mDX7, inIndex)); }
    unsigned long GetBytesPerRow() const { return ee_dx7sf_bytes_per_row(this->mDX7); }
    unsigned long GetHeight() const { return ee_dx7sf_logical_size(this->mDX7, this->mLogicalHeight, this->mLogicalShift, true); }
    unsigned char* GetMemoryAddress() const { return ee_dx7sf_memory(this->mDX7); }
    const GESurfaceDescription& GetSurfaceDescription() const { return *reinterpret_cast<const GESurfaceDescription*>(ee_dx7sf_description(this->mDX7)); }
    unsigned long GetWidth() const { return ee_dx7sf_logical_size(this->mDX7, this->mLogicalWidth, this->mLogicalShift, false); }

    // Image files (inType: GEImageFileType): Rust (ee_openformats surface_file.rs), GETexture.cpp forwards
    long Load(FSFileSpec& inFile, unsigned char inType);
    long Save(FSFileSpec& inFile, unsigned char inType);
    static long GetImageFileAttributes(FSFileSpec& inFile, unsigned char inType, unsigned long& outWidth,
                                       unsigned long& outHeight, unsigned long& outDepth);

    // port: logical size vs pixel size (docs/DATA_FORMATS.md "Texture packs")
    unsigned long GetLogicalShift() const { return this->mLogicalShift; }

    EeDx7Surface* mDX7;                     // the surface (ee_render dx7 surfobj.rs)

    ~GESurface() { ee_dx7sf_destroy(this->mDX7); }   // (exported protected: ??1GESurface@@MAE@XZ)
    unsigned long mLogicalShift = 0;        // port: see GetLogicalShift
    unsigned long mLogicalWidth = 0;        // port: see SetLogicalSize (0: none)
    unsigned long mLogicalHeight = 0;
};

#endif
