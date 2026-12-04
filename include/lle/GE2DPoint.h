// C:\EEX\Low-Level Engine\Graphics Engine\GE2DPoint.h (RECONSTRUCTION). Requires <vector>.
// The distances, the side test and the interpolation forward to Rust (ee_base point.rs; lle/GERust.h).
#ifndef LLE_GE2DPOINT_H
#define LLE_GE2DPOINT_H

#include "lle/GERust.h"

#include "lle/LLEForward.h"
#include "rust/base/records.h"

class GE2DPoint : public EeGe2DPoint {   // the Rust record (mX, mY; rust/base/math.h)
public:
    GE2DPoint() : EeGe2DPoint{0.0f, 0.0f} {}
    GE2DPoint(long inX, long inY) : EeGe2DPoint{(float)inX, (float)inY} {}
    GE2DPoint(float inX, float inY) : EeGe2DPoint{inX, inY} {}
    bool operator==(const GE2DPoint& inPoint) const { return this->mX == inPoint.mX && this->mY == inPoint.mY; }
    bool operator!=(const GE2DPoint& inPoint) const { return this->mX != inPoint.mX || this->mY != inPoint.mY; }
    GE2DPoint& operator+=(const GE2DPoint& inPoint) { return *this = GE2DPoint(this->mX + inPoint.mX, this->mY + inPoint.mY); }
    GE2DPoint& operator-=(const GE2DPoint& inPoint) { return *this = GE2DPoint(this->mX - inPoint.mX, this->mY - inPoint.mY); }
    float GetX() const { return this->mX; }
    float GetY() const { return this->mY; }
    void SetXY(float inX, float inY) { *this = GE2DPoint(inX, inY); }
};

#endif
