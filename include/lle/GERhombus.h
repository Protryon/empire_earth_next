// C:\EEX\Low-Level Engine\Graphics Engine\GERhombus.h (RECONSTRUCTION). A rectangle drawn as a four-vertex
// rasterizer vertex array, optionally rotated about its centre.
// port (R4.3, fifteenth part): a whole Rust object (ee_ge prim.rs, as GELine; GERhombus.cpp deleted). The vertices
// are top left, top right, bottom left, bottom right; the corners are ee_ge bitmap.rs's.
#ifndef LLE_GERHOMBUS_H
#define LLE_GERHOMBUS_H
#include "lle/LLEForward.h"
#include "rust/render/ge.h"
#include "lle/GERust.h"

class LLE_API GERhombus {
public:
    GERhombus() : mRust(ee_ge_game_prim_new(this, EeGePrimKind::Rhombus)) {}
    ~GERhombus() { ee_ge_prim_destroy(this->mRust); }
    void GetColorPerVertex(GEColor& outTopLeft, GEColor& outTopRight, GEColor& outBottomRight,
                           GEColor& outBottomLeft) const
        { ee_ge_prim_vertices4(this->mRust, EeGeBmpOp::VertexGetColor, &outTopLeft, &outTopRight, &outBottomRight, &outBottomLeft); }
    void SetColor(const GEColor& inColor)
        { ee_ge_prim_vertices4(this->mRust, EeGeBmpOp::VertexSetColor, &inColor, &inColor, &inColor, &inColor); }
    URust<EeGePrim> mRust;                        // the rhombus (ee_ge prim.rs)
};

#endif
