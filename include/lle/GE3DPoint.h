// C:\EEX\Low-Level Engine\Graphics Engine\GE3DPoint.h (RECONSTRUCTION). Requires GE2DPoint.h, <vector>. GEVector
#ifndef LLE_GE3DPOINT_H
#define LLE_GE3DPOINT_H
#include "lle/GERust.h"
#include "lle/LLEForward.h"
#include "rust/base/records.h"
class GEVector : public EeGeVector {   // the Rust record (mX, mY, mZ; rust/base/math.h)
public:
    GEVector() : EeGeVector{0.0f, 0.0f, 0.0f} {}
    GEVector(float inX, float inY, float inZ) : EeGeVector{inX, inY, inZ} {}
    float GetX() const { return this->mX; }  // inline (exported, ICF-folded with GE2DPoint's)
    float GetY() const { return this->mY; }
    float GetZ() const { return this->mZ; }
    void Scale(float inScale, GEVector& outVector) const { outVector = GEVector(inScale * this->mX, inScale * this->mY, inScale * this->mZ); }
};
class GE3DPoint : public EeGe3DPoint {   // the Rust record (mX, mY, mZ; rust/base/math.h)
public:
    GE3DPoint() : EeGe3DPoint{0.0f, 0.0f, 0.0f} {}
    GE3DPoint(float inX, float inY, float inZ) : EeGe3DPoint{inX, inY, inZ} {}
    GE3DPoint(const GETransformation& inTransformation);   // at its position (lle/GETransformation.h)
    float GetX() const { return this->mX; }
    float GetY() const { return this->mY; }
    float GetZ() const { return this->mZ; }
};
#endif
