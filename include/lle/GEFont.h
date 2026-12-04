// C:\EEX\Low-Level Engine\Graphics Engine\GEFont.h (RECONSTRUCTION). A platform font, its name, size, style and
// quality, and the glyph bitmap the font table gives it.
// port (R4.3, sixteenth part): the font is a whole Rust object (ee_ge smallobj.rs; GEFont.cpp deleted): its only member
// besides the reference count is the object, the methods forward, and GEObjectHost (GEBitmap.cpp) makes the calls on
// the name, the bitmap and the platform font.
#ifndef LLE_GEFONT_H
#define LLE_GEFONT_H
#include <stdint.h>
#include "lle/LLEForward.h"
#include "lle/GERust.h"
#include "rust/render/gestate.h"
#include "rust/render/ge.h"   // the font bitmap (ee_ge fbobj.rs), its host's EeGeFbOp

// C:\EEX\Low-Level Engine\Graphics Engine\GEFontBitmap.h (RECONSTRUCTION; folded here in LLE/UI round 2).
// GEFontBitmap.cpp 0x100152e4..0x100166d3. The implicit copy members (0x1001064c/0x1001068b) are emitted by
// GEBoundingBox.cpp's inline block. The class is a shell over a whole Rust object (ee_ge fbobj.rs).
// port (R4.3, tenth part): the glyph cells (the original's GEFBCharacter, sizeof 0x2c: texture coordinates, the cell
// rectangle, the referenced texture, the scales) live in the Rust object (EeGeFbCharacter).
class LLE_API GEFontBitmap : public UReferenceCounter {
public:
    long Draw(GEText* inText, const GERectangle& inRectangle, GERasterizer* inRasterizer, unsigned long inScreen)
        { return ee_ge_fb_draw(this->mRust, inText, GERust(inRectangle), inRasterizer, inScreen); }
    ~GEFontBitmap() { ee_ge_fb_destroy(this->mRust); }

    URust<EeGeFontBitmap> mRust;
};

class LLE_API GEFont : public UReferenceCounter {
public:
    // a font as CreateFont made one (name, pixel size, bold/italic/underline style, quality: only the antialiased
    // quality is antialiased) and its height (tmHeight)
    GEFont(const UString& inName, unsigned long inSize, unsigned long inStyle, unsigned long inQuality)
        : UReferenceCounter(URefKind<GEFont>(EeRefKind::GeFont)), mRust(ee_ge_game_font_new(this, &inName, inSize, inStyle, inQuality)) {}
    ~GEFont() { ee_ge_font_destroy(this->mRust); }
    const UString& GetFontName() const { return *static_cast<const UString*>(ee_ge_font_name(this->mRust)); }
    unsigned long GetFontQuality() const { return (unsigned long)ee_ge_font_value(this->mRust, EeGeFontValue::Quality); }
    unsigned long GetFontSize() const { return (unsigned long)ee_ge_font_value(this->mRust, EeGeFontValue::Size); }
    unsigned long GetFontStyle() const { return (unsigned long)ee_ge_font_value(this->mRust, EeGeFontValue::Style); }
    long GetHeight() const { return ee_ge_font_value(this->mRust, EeGeFontValue::Height); }
    URust<EeGeFont> mRust;                        // the font (ee_ge smallobj.rs)
};

#endif
