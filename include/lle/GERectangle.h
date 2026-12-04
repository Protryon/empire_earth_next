#ifndef LLE_GERECTANGLE_H
#define LLE_GERECTANGLE_H
#include "lle/LLEForward.h"
#include "rust/base/records.h"
class GERectangle : public EeGeRectangle {
public:
    float GetBottom() const { return mBottom; }
    float GetLeft() const { return mLeft; }
    float GetRight() const { return mRight; }
    float GetTop() const { return mTop; }
    float GetHeight() const { return mBottom - mTop; }
    float GetWidth() const { return mRight - mLeft; }
    GERectangle() : EeGeRectangle{0.0f, 0.0f, 0.0f, 0.0f} {}
    GERectangle(const GE2DPoint& tl, const GE2DPoint& br) : EeGeRectangle{br.mY, tl.mX, br.mX, tl.mY} {}
    GERectangle(float l, float t, float r, float b) : EeGeRectangle{b, l, r, t} {}
    GERectangle(const GE2DPoint& tl, float w, float h) : EeGeRectangle{tl.mY + (h - 1.0f), tl.mX, tl.mX + (w - 1.0f), tl.mY} {}
    bool Contains(const GE2DPoint& p) const { return p.mX >= mLeft && p.mX <= mRight && p.mY >= mTop && p.mY <= mBottom; }
    GE2DPoint GetTopLeft() const { return GE2DPoint(mLeft, mTop); }
};
#endif
