// C:\EEX\Low-Level Engine\Graphics Engine\GERasterizer.h (RECONSTRUCTION). Whole in Rust (ee_render ge/dx7 rastobj.rs).
#ifndef LLE_GERASTERIZER_H
#define LLE_GERASTERIZER_H
#include "rust/render/gestate.h"
#include "rust/render/ge.h"
#include "rust/render/dx7.h"
#include "lle/LLEForward.h"
#include "lle/GERust.h"
#include "lle/GEBitmap.h"
#include "lle/GEText.h"
#include "lle/GESurface.h"
#include "lle/GETerrainMesh.h"
#include "GEWindow.h"
class LLE_API GERasterizer {
public:
    long ActivateScreen(unsigned long inScreen, GETextureManager* inManager, GEWindow* inWindow,
                        unsigned long inBackBuffers, bool inZBuffer, unsigned long inZBufferFormat)
        { return ee_dx7r_activate_screen(this->mDX7, inScreen, inManager, inWindow, ee_ge_win_size(inWindow->mRust, false), ee_ge_win_size(inWindow->mRust, true), inBackBuffers, inZBuffer, inZBufferFormat); }
    long Draw(GEText* inText, GESurface* inTarget) { return ee_dx7r_draw_text(inText, NULL, *inTarget); }
    long Draw(GEText* inText, const GERectangle& inRectangle, GESurface* inTarget)
    {
        return static_cast<GEFontBitmap*>(ee_ge_font_bitmap(static_cast<const GEFont*>(inText->GetFont())->mRust)) != NULL
                   ? (static_cast<GEFontBitmap*>(ee_ge_font_bitmap(static_cast<const GEFont*>(inText->GetFont())->mRust)))->Draw(inText, inRectangle, this, 0)
                   : ee_dx7r_draw_text_clipped(inText, reinterpret_cast<const float(*)[4]>(&inRectangle), *inTarget);
    }
    long Activate() { return (long)ee_ge_rast_activate(this->mRust); }
    const UString& GetName() const { return *reinterpret_cast<const UString*>(ee_ge_rast_get(this->mRust, EeGeRastVal::Name)); }
    static GERasterizer* GetRasterizer(unsigned long inIndex) { return static_cast<GERasterizer*>(ee_ge_rast_list(3, NULL, inIndex)); }
    GEScreen* GetScreen(unsigned long inScreen) const { return static_cast<GEScreen*>(ee_ge_rast_screen(this->mRust, inScreen)->screen); }
    unsigned long GetScreenCount() const { return (unsigned long)ee_ge_rast_get(this->mRust, EeGeRastVal::ScreenCount); }
    GETextureManager* GetTextureManager(unsigned long inScreen) const { return this->GetScreen(inScreen)->GetTextureManager(); }
    GEWindow* GetWindow(unsigned long inScreen) const { return static_cast<GEWindow*>(ee_ge_rast_screen(this->mRust, inScreen)->window); }
    GERasterizer(const UString& inName, bool inTnL);
    explicit GERasterizer(const UString& inName);
    ~GERasterizer() { ee_dx7r_destroy_all(this, this->mRust, this->mDX7); }
    long ActivateRasterizer() { return this->mDX7 != NULL ? ee_dx7r_activate_rasterizer(this->mDX7) : kErrorOK; }
    URust<EeGeRasterizer> mRust;
    EeDx7Rasterizer* mDX7 = NULL;
};
static_assert(sizeof(GERasterizer) == 2 * sizeof(void*) && offsetof(GERasterizer, mDX7) == sizeof(void*), "gamecpp rast.rs");
#endif
