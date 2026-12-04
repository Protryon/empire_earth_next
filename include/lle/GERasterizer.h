// C:\EEX\Low-Level Engine\Graphics Engine\GERasterizer.h (RECONSTRUCTION; GERasterizer.cpp is a __FILE__ anchor at
// ~0x10023807). Abstract base of the renderer plug-ins (DX7HRDisplay DX7Rasterizer 0x10324 gives slot order and
// signatures). The accessors are inline (GEBitmap.cpp emits them first, 0x1000ed7c..).
#ifndef LLE_GERASTERIZER_H
#define LLE_GERASTERIZER_H

#include <vector>
#include <utility>
#include "rust/render/gestate.h"
#include "rust/render/ge.h"
#include "rust/render/dx7.h"

#include "lle/LLEForward.h"
#include "lle/GERust.h"
#include "lle/GEBitmap.h"
#include "lle/GEText.h"
#include "lle/GESurface.h"
#include "lle/GETerrainMesh.h"
#include "lle/GEVertexArray.h"
#include "GEWindow.h"

// The screen's render state is the Rust record EeGeRastScreen (rust/crates/ee_render/src/ge rastobj.rs).
struct EeGeRasterizer;                      // rust/ee_ge.h

class LLE_API GERasterizer {                // sizeof 0x68 in the original (vector deleting dtor 0xf279)
public:
    // port (LLE round 12): the plug-in's virtuals went with the plug-in boundary. The game links one rasterizer, the
    // DX7 one (rust/crates/ee_render/src/dx7 rastobj.rs; DX7Rasterizer, folded in here), so each method calls its Rust
    // object (mDX7) directly.
    // (the GE types its members call are included above.)

    // Sets up a screen's primary, back buffer and optional Z-buffer (flipping chain full screen, offscreen buffer
    // windowed), activates Direct3D on them and forces every render state to its default
    long ActivateScreen(unsigned long inScreen, GETextureManager* inManager, GEWindow* inWindow,
                        unsigned long inBackBuffers, bool inZBuffer, unsigned long inZBufferFormat)
        { return ee_dx7r_activate_screen(this->mDX7, inScreen, inManager, inWindow, ee_ge_win_size(inWindow->mRust, false), ee_ge_win_size(inWindow->mRust, true), inBackBuffers, inZBuffer, inZBufferFormat); }
    // A polygon array of the given size (16-bit indices: the renderer's DX7PolygonArray, now GEPolygonArray's); a
    // vertex array of type 0 (standard: DX7StandardVertexArray) or 1 (coloured: DX7StdColorVertexArray), else null
    GEPolygonArray* CreatePolygonArray(unsigned long inCount) { return new GEPolygonArray(inCount); }
    GEVertexArray* CreateVertexArray(unsigned long inType, unsigned long inCount)   // slot 0x2c
        { return inType <= 1 ? new GEVertexArray(inType, inCount) : NULL; }
    // a text with the platform fonts on the target, aligned; shadow fonts get a black or white shadow 1 pixel down-right
    long Draw(GEText* inText, GESurface* inTarget) { return ee_dx7r_draw_text(inText, NULL, *inTarget); }
    // a text clipped to a rectangle: with the font's bitmap font when it has one, else as the one above
    long Draw(GEText* inText, const GERectangle& inRectangle, GESurface* inTarget)
    {
        return static_cast<GEFontBitmap*>(ee_ge_font_bitmap(static_cast<const GEFont*>(inText->GetFont())->mRust)) != NULL
                   ? (static_cast<GEFontBitmap*>(ee_ge_font_bitmap(static_cast<const GEFont*>(inText->GetFont())->mRust)))->Draw(inText, inRectangle, this, 0)
                   : ee_dx7r_draw_text_clipped(inText, reinterpret_cast<const float(*)[4]>(&inRectangle), *inTarget);
    }
    // sets the viewport rectangle and depth range on the device and marks the 2D/3D transforms for refresh
    void SetViewport(const GEViewport& inViewport, unsigned long inScreen) { ee_dx7r_set_viewport(this->mDX7, &inViewport, inScreen); }
    long Activate() { return (long)ee_ge_rast_activate(this->mRust); }
    float GetFramesPerSecond(unsigned long inScreen) const { return ee_ge_rast_screen(this->mRust, inScreen)->frames_per_second; }
    const UString& GetName() const { return *reinterpret_cast<const UString*>(ee_ge_rast_get(this->mRust, EeGeRastVal::Name)); }
    GESurface* GetPrimarySurface(unsigned long inScreen) const { return static_cast<GESurface*>(ee_ge_rast_screen(this->mRust, inScreen)->primary_surface); }
    static GERasterizer* GetRasterizer(unsigned long inIndex) { return static_cast<GERasterizer*>(ee_ge_rast_list(3, NULL, inIndex)); }
    GEScreen* GetScreen(unsigned long inScreen) const { return static_cast<GEScreen*>(ee_ge_rast_screen(this->mRust, inScreen)->screen); }
    unsigned long GetScreenCount() const { return (unsigned long)ee_ge_rast_get(this->mRust, EeGeRastVal::ScreenCount); }
    GESurface* GetSecondarySurface(unsigned long inScreen) const { return static_cast<GESurface*>(ee_ge_rast_screen(this->mRust, inScreen)->secondary_surface); }
    GETextureManager* GetTextureManager(unsigned long inScreen) const { return this->GetScreen(inScreen)->GetTextureManager(); }
    GEViewport& GetViewport(unsigned long inScreen) const { return *reinterpret_cast<GEViewport*>(&ee_ge_rast_screen(this->mRust, inScreen)->viewport); }
    GEWindow* GetWindow(unsigned long inScreen) const { return static_cast<GEWindow*>(ee_ge_rast_screen(this->mRust, inScreen)->window); }
    // the DX7 rasterizer of the given name (inTnL: its T&L flavour); the game has one (DX7TnLRasterizer). Without inTnL,
    // a rasterizer with no device (tools/eemodel/storegate: model and texture loads, no draws)
    GERasterizer(const UString& inName, bool inTnL);
    explicit GERasterizer(const UString& inName);
    // destroys the DX7 records (the 2D draw list forgetting them first), then the debug font and text and the drawing lock
    ~GERasterizer() { ee_dx7r_destroy_all(this, this->mRust, this->mDX7); }   // slot 0x114
    // The original's eight pure slots after the dtor (vtable 0x10097954 ends at 0x138; DX7HRDisplay.dll's exports
    // ?ActivateRasterizer@DX7Rasterizer@@MAEJXZ, ...). Activate calls ActivateRasterizer and keys mIsActivated on its
    // keseOK result: it enumerates the DirectDraw devices into screens and makes this the active rasterizer. Textures
    // need no handle here (the original's CreateTextureHandle, DestroyTextureHandle and PromoteTexture are gone).
    long ActivateRasterizer() { return this->mDX7 != NULL ? ee_dx7r_activate_rasterizer(this->mDX7) : kErrorOK; }   // slot 0x118

    // The state is Rust's (rust/crates/ee_render/src/ge rastobj.rs: the colours, the screen records, the debug font and text,
    // the drawing lock, the ripple, the culling, the flags, the name, the screen id, and the statics sRasterizers and
    // sActiveRasterizer); every call it makes on another object goes through GERasterizerHost (GERasterizer.cpp).
    URust<EeGeRasterizer> mRust;
    EeDx7Rasterizer* mDX7 = NULL;           // the DX7 rasterizer (ee_dx7 rastobj.rs; none in the store gate)
};
// the game's Rust reads the two members in place (ee_game gamecpp rast.rs GeRasterizerCxx)
static_assert(sizeof(GERasterizer) == 2 * sizeof(void*) && offsetof(GERasterizer, mDX7) == sizeof(void*), "gamecpp rast.rs");

#endif
