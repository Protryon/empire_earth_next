#ifndef LLE_GETEXT_H
#define LLE_GETEXT_H
#include <stdint.h>
#include "lle/LLEForward.h"
#include "lle/GEColor.h"
#include "lle/UWideString.h"
#include "rust/render/gestate.h"
#include "rust/render/ge.h"
class LLE_API GEFontBitmap : public UReferenceCounter {
public:
    long Draw(GEText* t, const GERectangle& r, GERasterizer* z, unsigned long s) { return ee_ge_fb_draw(this->mRust, t, GERust(r), z, s); }
    ~GEFontBitmap() { ee_ge_fb_destroy(this->mRust); }
    URust<EeGeFontBitmap> mRust;
};
class LLE_API GEFont : public UReferenceCounter {
public:
    GEFont(const UString& n, unsigned long sz, unsigned long st, unsigned long q)
        : UReferenceCounter(URefKind<GEFont>(EeRefKind::GeFont)), mRust(ee_ge_game_font_new(this, &n, sz, st, q)) {}
    ~GEFont() { ee_ge_font_destroy(this->mRust); }
    const UString& GetFontName() const { return *static_cast<const UString*>(ee_ge_font_name(this->mRust)); }
    unsigned long GetFontQuality() const { return (unsigned long)ee_ge_font_value(this->mRust, EeGeFontValue::Quality); }
    unsigned long GetFontSize() const { return (unsigned long)ee_ge_font_value(this->mRust, EeGeFontValue::Size); }
    unsigned long GetFontStyle() const { return (unsigned long)ee_ge_font_value(this->mRust, EeGeFontValue::Style); }
    long GetHeight() const { return ee_ge_font_value(this->mRust, EeGeFontValue::Height); }
    URust<EeGeFont> mRust;
};
class LLE_API GEText {
public:
    static GEText* Make(GEFont* f) { return static_cast<GEText*>(ee_ge_text_make(f)); }
    static void Free(GEText* t) { ee_ge_text_free(t); }
    GEText() = delete;
    ~GEText() = delete;
    void operator=(const GEText& t) { ee_ge_text_assign(this->mRust, t.mRust); }
    const GEColor& GetFgColor() const { return *reinterpret_cast<const GEColor*>(ee_ge_text_color(this->mRust, true)); }
    GEFont* GetFont() const { return static_cast<GEFont*>(ee_ge_text_font(this->mRust)); }
    const UWideString& GetText() const { return *static_cast<const UWideString*>(ee_ge_text_string(this->mRust)); }
    const GERectangle& GetTextExtent() const { return *reinterpret_cast<const GERectangle*>(ee_ge_text_extent_of(this->mRust)); }
    void SetAlignment(unsigned long a) { ee_ge_text_set_alignment(this->mRust, a); }
    void SetBgColor(const GEColor& c) { *reinterpret_cast<GEColor*>(ee_ge_text_color(this->mRust, false)) = c; }
    void SetFgColor(const GEColor& c) { *reinterpret_cast<GEColor*>(ee_ge_text_color(this->mRust, true)) = c; }
    void SetFont(GEFont* f) { ee_ge_text_set_font(this->mRust, f); }
    void SetIsTransparent(bool t) { ee_ge_text_set_transparent(this->mRust, t); }
    void SetLocation(const GE2DPoint& p) { *reinterpret_cast<GE2DPoint*>(ee_ge_text_location(this->mRust)) = p; }
    void SetText(const UWideString& t) { ee_ge_text_set_text(this->mRust, &t); }
    EeGeText* GetRust() const { return this->mRust; }
    URust<EeGeText> mRust;
};
#endif
