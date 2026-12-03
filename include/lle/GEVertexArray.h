// C:\EEX\Low-Level Engine\Graphics Engine\GEVertexArray.h (RECONSTRUCTION). Abstract in the original (DX7HRDisplay
// DX7StandardVertexArray 0x105c8 gives the slot order).
//
// port (R4.3 part 17): concrete. The renderer's two arrays (DX7StandardVertexArray: GXVERTEX, type 0;
// DX7StdColorVertexArray: GXVERTEX_STD_COLOR, type 1) were trampolines over one Rust array each: they are this class
// over ee_render geval vertarr.rs, and the draws read the vertices in place (mVertices). The model's calls are on the Rust array (ee_ge modobj.rs array_op); the store gate makes these arrays too,
// with its capture on (geval vertarr_capture.rs). The values travel as floats (GEColor, GE3DPoint, GEVector: three;
// GETextureCoordinate: two).
#ifndef LLE_GEVERTEXARRAY_H
#define LLE_GEVERTEXARRAY_H

#include <stddef.h>
#include "lle/GERust.h"

#include "lle/LLEForward.h"

// LLE/UI round 13: no vtable (nothing overrode a slot; Rust reads the layout, ee_render ge cppobj.rs CppArray) and only
// what the C++ calls: the model's and the primitives' calls are on the Rust array.
class LLE_API GEVertexArray {
public:
    GEVertexArray(unsigned long inType, unsigned long inCount)   // type 0 standard, 1 coloured
        : mRust(ee_ge_va_new(inType, inCount)) { this->mVertices = ee_ge_va_vertices(this->mRust); }
    ~GEVertexArray() { ee_ge_va_destroy(this->mRust); }
    unsigned long GetType() const { return ee_ge_va_type(this->mRust); }
    void SetVertex(const GEColor& inColor, const GE3DPoint& inPoint, const GEVector& inNormal,
                   const GETextureCoordinate& inCoordinate, float inOpacity, unsigned long inIndex)
    {
        ee_ge_va_set_vertex(this->mRust, Floats(&inColor), Floats(&inPoint), Floats(&inNormal), Floats(&inCoordinate),
                            inOpacity, inIndex);
    }
    void* GetVertices() const { return this->mVertices; }   // the GPU's vertices (GXVERTEX or GXVERTEX_STD_COLOR)

    static float* Floats(const void* inValue) { return reinterpret_cast<float*>(const_cast<void*>(inValue)); }

    void* mVertices;                        // the Rust array's vertices
    EeGeVertexArray* mRust;
};

// C:\EEX\Low-Level Engine\Graphics Engine\GEPolygonArray.h (RECONSTRUCTION; folded here in LLE/UI round 2). Abstract
// in the original (DX7HRDisplay DX7PolygonArray gives the slot order).
//
// port (R4.3 part 17): concrete over ee_render geval vertarr.rs (the renderer's DX7PolygonArray, 16-bit triangle
// indices, merged in); the draws read the indices in place (mIndices); the model's calls are on the Rust array (ee_ge
// modobj.rs array_op).
// LLE/UI round 13: no vtable (as GEVertexArray).
class LLE_API GEPolygonArray {
public:
    explicit GEPolygonArray(unsigned long inCount) : mRust(ee_ge_pa_new(inCount)) { this->mIndices = ee_ge_pa_indices(this->mRust); }
    ~GEPolygonArray() { ee_ge_pa_destroy(this->mRust); }
    const unsigned short* GetIndices() const { return this->mIndices; }   // three per triangle

    unsigned short* mIndices;               // the Rust array's indices
    EeGePolygonArray* mRust;
};

static_assert(offsetof(GEVertexArray, mVertices) == 0 && offsetof(GEVertexArray, mRust) == sizeof(void*) &&
              offsetof(GEPolygonArray, mIndices) == 0 && offsetof(GEPolygonArray, mRust) == sizeof(void*),
              "ee_render ge cppobj.rs CppArray");

#endif
