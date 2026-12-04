#ifndef LLE_GETRANSFORMATION_H
#define LLE_GETRANSFORMATION_H
#include "lle/LLEForward.h"
#include "rust/base/records.h"
class GEOrientation : public EeGeOrientation { public: GEOrientation() : EeGeOrientation{0.0f, 0.0f, 0.0f} {} };
class GETransformation : public EeGeTransformation {
public:
    GETransformation() { ee_ge_t_identity(GERust(*this)); }
    GETransformation(bool) {}
    GETransformation(const float m[4][4]) { ee_ge_t_copy(GERust(*this), reinterpret_cast<const float(*)[4][4]>(m)); }
    void Apply(const GE2DPoint& p, GE2DPoint& o) const
        { o.mX = p.GetY() * mMatrix[0][1] + p.GetX() * mMatrix[0][0] + mMatrix[0][3]; o.mY = p.GetX() * mMatrix[1][0] + p.GetY() * mMatrix[1][1] + mMatrix[1][3]; }
    void GetPosition(GE3DPoint& o) const { o = GE3DPoint(GetX(), GetY(), GetZ()); }
    float GetX() const { return mMatrix[0][3]; }
    float GetY() const { return mMatrix[1][3]; }
    float GetZ() const { return mMatrix[2][3]; }
    void Scale(float x, float y, float z) { ee_ge_t_scale(GERust(*this), x, y, z); }
    void SetOrientationYPR(float y, float p, float r) { ee_ge_t_set_orientation(GERust(*this), 4, y, p, r); }
    void SetPosition(const GE3DPoint& p) { SetPosition(p.GetX(), p.GetY(), p.GetZ()); }
    void SetPosition(float x, float y, float z) { mMatrix[0][3] = x; mMatrix[1][3] = y; mMatrix[2][3] = z; }
};
inline GE3DPoint::GE3DPoint(const GETransformation& t) : EeGe3DPoint{t.GetX(), t.GetY(), t.GetZ()} {}
#endif
