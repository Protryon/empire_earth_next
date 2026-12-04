// C:\EEX\Low-Level Engine\Graphics Engine\GETransformation.h (RECONSTRUCTION). Requires GE2DPoint.h, GE3DPoint.h
// (GEVector). GEOrientation (GEOrientation.h in the original) is here too (LLE/UI round 2). The matrix algorithms
// are Rust (ee_base transform.rs, ee_render geval values.rs; lle/GERust.h): the simulation copies transformations
// everywhere, as the sixteen floats as they are (bit for bit), and compares them as IEEE does (a NaN never equals).
#ifndef LLE_GETRANSFORMATION_H
#define LLE_GETRANSFORMATION_H

#include "lle/GERust.h"

#include "lle/LLEForward.h"
#include "rust/base/records.h"

// C:\EEX\Low-Level Engine\Graphics Engine\GEOrientation.h (RECONSTRUCTION, minimal: what GETransformation's
// orientation overloads read). Yaw/pitch/roll order from GETransformation::Rotate(const GEOrientation&) 0xd828.
class GEOrientation : public EeGeOrientation {   // the Rust record (mYaw, mPitch, mRoll; rust/base/math.h)
public:
    GEOrientation() : EeGeOrientation{0.0f, 0.0f, 0.0f} {}
};

class GETransformation : public EeGeTransformation {   // the Rust record (mMatrix: row-major 4x4, the translation in
public:                                                // column 3; rust/base/math.h)
    GETransformation() { ee_ge_t_identity(GERust(*this)); }
    GETransformation(bool inInitialize) {}
    GETransformation(const float inMatrix[4][4]) { ee_ge_t_copy(GERust(*this), reinterpret_cast<const float(*)[4][4]>(inMatrix)); }
    void Apply(const GE2DPoint& inPoint, GE2DPoint& outPoint) const
    {
        outPoint.mX = inPoint.GetY() * this->mMatrix[0][1] + inPoint.GetX() * this->mMatrix[0][0] + this->mMatrix[0][3];
        outPoint.mY = inPoint.GetX() * this->mMatrix[1][0] + inPoint.GetY() * this->mMatrix[1][1] + this->mMatrix[1][3];
    }
    void Apply(const GE3DPoint& inPoint, GE3DPoint& outPoint) const
    {
        outPoint.mX = inPoint.GetZ() * this->mMatrix[0][2] + inPoint.GetY() * this->mMatrix[0][1] + inPoint.GetX() * this->mMatrix[0][0] + this->mMatrix[0][3];
        outPoint.mY = inPoint.GetX() * this->mMatrix[1][0] + inPoint.GetZ() * this->mMatrix[1][2] + inPoint.GetY() * this->mMatrix[1][1] + this->mMatrix[1][3];
        outPoint.mZ = inPoint.GetX() * this->mMatrix[2][0] + inPoint.GetZ() * this->mMatrix[2][2] + inPoint.GetY() * this->mMatrix[2][1] + this->mMatrix[2][3];
    }
    void Apply(const GEVector& inVector, GEVector& outVector) const
    {
        outVector.mX = inVector.GetZ() * this->mMatrix[0][2] + inVector.GetY() * this->mMatrix[0][1] + inVector.GetX() * this->mMatrix[0][0];
        outVector.mY = inVector.GetX() * this->mMatrix[1][0] + inVector.GetZ() * this->mMatrix[1][2] + inVector.GetY() * this->mMatrix[1][1];
        outVector.mZ = inVector.GetX() * this->mMatrix[2][0] + inVector.GetZ() * this->mMatrix[2][2] + inVector.GetY() * this->mMatrix[2][1];
    }
    // this x other into outTransformation (the bottom row copied from the other)
    void Apply(const GETransformation& inTransformation, GETransformation& outTransformation) const
        { ee_ge_t_compose(GERust(*this), GERust(inTransformation), GERust(outTransformation)); }
    // yaw, pitch and roll from the rotation part
    void ConvertToOrientation(GEOrientation& outOrientation) const { ee_ge_t_orientation(GERust(*this), GERust(outOrientation)); }
    // the distance to a point with the full-precision square root
    float DistanceTo(const GE3DPoint& inPoint) const { return ee_ge_t_distance_to_point(GERust(*this), GERust(inPoint)); }
    // inline: the exported COMDAT sits in GE3DPoint.cpp's GETransformation block (0x1000d783); GEQuaternion
    // (0x10023219) reads every element through it (fld + faddp/fsubp, no memory operands)
    float GetElement(unsigned long inRow, unsigned long inColumn) const { return this->mMatrix[inRow][inColumn]; }
    void GetPosition(GE3DPoint& outPosition) const { outPosition = GE3DPoint(this->GetX(), this->GetY(), this->GetZ()); }
    float GetX() const { return this->mMatrix[0][3]; }  // exported, ICF-folded (0x10058d38)
    float GetY() const { return this->mMatrix[1][3]; }
    float GetZ() const { return this->mMatrix[2][3]; }
    void Scale(float inX, float inY, float inZ) { ee_ge_t_scale(GERust(*this), inX, inY, inZ); }   // applied before it
    // the rotation from yaw, pitch and roll applied in the order the name gives (the position kept)
    void SetOrientationYPR(float inYaw, float inPitch, float inRoll) { ee_ge_t_set_orientation(GERust(*this), 4, inYaw, inPitch, inRoll); }
    void SetPosition(const GE3DPoint& inPosition) { this->SetPosition(inPosition.GetX(), inPosition.GetY(), inPosition.GetZ()); }
    // inline: SetPosition(const GE3DPoint&) 0xd93d loads z, y, x (call arguments) then stores
    void SetPosition(float inX, float inY, float inZ) { mMatrix[0][3] = inX; mMatrix[1][3] = inY; mMatrix[2][3] = inZ; }
    void SetX(float inX) { this->mMatrix[0][3] = inX; }  // exported, ICF-folded
    void SetY(float inY) { this->mMatrix[1][3] = inY; }
    void SetZ(float inZ) { this->mMatrix[2][3] = inZ; }
};

inline GE3DPoint::GE3DPoint(const GETransformation& inTransformation)
    : EeGe3DPoint{inTransformation.GetX(), inTransformation.GetY(), inTransformation.GetZ()} {}

#endif
