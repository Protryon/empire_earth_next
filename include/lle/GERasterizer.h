#ifndef LLE_GERASTERIZER_H
#define LLE_GERASTERIZER_H
#include "rust/render/gestate.h"
#include "rust/render/ge.h"
#include "rust/render/dx7.h"
#include "lle/LLEForward.h"
#include "lle/GEText.h"
#include "lle/GESurface.h"
#include "lle/GETerrainMesh.h"
#include "GEWindow.h"
class LLE_API GEBitmap : public UReferenceCounter {
public:
    static GEBitmap* Make() { return static_cast<GEBitmap*>(ee_ge_bitmap_make()); }
    void GetColorPerVertex(GEColor& a, GEColor& b, GEColor& c, GEColor& d) const { ee_ge_bmp_quad(this->mRust, EeGeBmpQuadCall::Colors, &a, &b, &c, &d); }
    GETexture* GetTexture(unsigned long s) const { return (GETexture*)ee_ge_bmp_texture(this->mRust, s); }
    void SetColor(const GEColor& c) { ee_ge_bmp_quad(this->mRust, EeGeBmpQuadCall::SetColors, &c, &c, &c, &c); }
    void SetTexture(GETexture* t, unsigned long s) { ee_ge_bmp_set_texture(this->mRust, t, s); }
    EeGeBitmap* GetRust() const { return this->mRust; }
    URust<EeGeBitmap> mRust;
    GEBitmap() = delete;
    ~GEBitmap() = delete;
};
class LLE_API GERasterizer {
public:
    long ActivateScreen(unsigned long s, GETextureManager* m, GEWindow* w, unsigned long bb, bool zb, unsigned long zf)
        { return ee_dx7r_activate_screen(this->mDX7, s, m, w, ee_ge_win_size(w->mRust, false), ee_ge_win_size(w->mRust, true), bb, zb, zf); }
    long Draw(GEText* t, GESurface* s) { return ee_dx7r_draw_text(t, NULL, *s); }
    long Draw(GEText* t, const GERectangle& r, GESurface* s)
    {
        auto* fb = static_cast<GEFontBitmap*>(ee_ge_font_bitmap(static_cast<const GEFont*>(t->GetFont())->mRust));
        return fb ? fb->Draw(t, r, this, 0) : ee_dx7r_draw_text_clipped(t, reinterpret_cast<const float(*)[4]>(&r), *s);
    }
    long Activate() { return (long)ee_ge_rast_activate(this->mRust); }
    const UString& GetName() const { return *reinterpret_cast<const UString*>(ee_ge_rast_get(this->mRust, EeGeRastVal::Name)); }
    static GERasterizer* GetRasterizer(unsigned long i) { return static_cast<GERasterizer*>(ee_ge_rast_list(3, NULL, i)); }
    GEScreen* GetScreen(unsigned long s) const { return static_cast<GEScreen*>(ee_ge_rast_screen(this->mRust, s)->screen); }
    unsigned long GetScreenCount() const { return (unsigned long)ee_ge_rast_get(this->mRust, EeGeRastVal::ScreenCount); }
    GEWindow* GetWindow(unsigned long s) const { return static_cast<GEWindow*>(ee_ge_rast_screen(this->mRust, s)->window); }
    GERasterizer(const UString& inName, bool inTnL);
    explicit GERasterizer(const UString& inName);
    ~GERasterizer() { ee_dx7r_destroy_all(this, this->mRust, this->mDX7); }
    URust<EeGeRasterizer> mRust;
    EeDx7Rasterizer* mDX7 = NULL;
};
static_assert(sizeof(GERasterizer) == 2 * sizeof(void*) && offsetof(GERasterizer, mDX7) == sizeof(void*), "gamecpp rast.rs");
#endif
