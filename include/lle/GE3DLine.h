// C:\EEX\Low-Level Engine\Graphics Engine\GE3DLine.h (RECONSTRUCTION).
#ifndef LLE_GE3DLINE_H
#define LLE_GE3DLINE_H
#include "lle/GERust.h"
#include "lle/LLEForward.h"
#include "rust/base/records.h"
class GE3DLine : public EeGe3DLine {
public:
    GE3DLine() : EeGe3DLine{{0.0f, 0.0f, 0.0f}, {1.0f, 0.0f, 0.0f}} {}
    GE3DLine(const GE3DPoint& inStart, const GE3DPoint& inEnd)
        : EeGe3DLine{inStart, {inEnd.mX - inStart.mX, inEnd.mY - inStart.mY, inEnd.mZ - inStart.mZ}} {}
    GE3DLine(const GE3DPoint& inStart, const GEVector& inDirection) : EeGe3DLine{inStart, inDirection} {}
    void Define(const GE3DPoint& inStart, const GE3DPoint& inEnd) { *this = GE3DLine(inStart, inEnd); }
};
class GE3DPlane : public EeGe3DPlane {
public:
    GE3DPlane() : EeGe3DPlane{{0.0f, 0.0f, 0.0f}, {0.0f, 0.0f, 1.0f}} {}
};
#endif
