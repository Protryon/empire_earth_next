// C:\EEX\Low-Level Engine\Graphics Engine\GELine.h (RECONSTRUCTION). A two-vertex line in a rasterizer vertex array.
// port (R4.3, fifteenth part): the line is a whole Rust object (ee_ge prim.rs; GELine.cpp deleted): its only member is
// the object, the methods forward, and the bitmap's host (GEVertexHost) makes the calls on the vertex array and the
// textures. Lines are drawn as arrays (GERasterizer::Draw(GELine*, count)): sizeof is one pointer.
#ifndef LLE_GELINE_H
#define LLE_GELINE_H

#include "rust/base/math.h"   // the line (ee_ge prim.rs), the host's EeGeBmpOp
#include "rust/render/ge.h"

#include "lle/LLEForward.h"

class LLE_API GELine {
public:
    URust<EeGePrim> mRust;                        // the line (ee_ge prim.rs)
};

#endif
