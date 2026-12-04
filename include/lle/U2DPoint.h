// Low-Level Engine U2DPoint header, as seen by its includers. Inferred: only what an includer's codegen
#ifndef LLE_U2DPOINT_H
#define LLE_U2DPOINT_H
#include "rust/base/math.h"   // GetLineTiles, the file forms
#include <type_traits>
template <class T> class U2DPoint {
public:
    U2DPoint() : mX(0), mY(0) {}           // zero-filled: GETerrainMesh.cpp static arrays 0x1002c1ba (and dword, 0),
#ifdef LLE_EXE_HEADERS   // the exe's U2DPoint.h takes the coordinates by const reference (AddGraphSeries 0x2764e0
    U2DPoint(const T& inX, const T& inY) : mX(inX), mY(inY) {}
#else
    U2DPoint(T inX, T inY) : mX(inX), mY(inY) {}
#endif
#if defined(LOWLEVELENGINE_EXPORTS) || defined(LLE_EXE_HEADERS)
    ~U2DPoint() {}
#endif
    bool operator!=(const U2DPoint& inPoint) const { return this->mX != inPoint.mX || this->mY != inPoint.mY; }
    T GetX() const { return this->mX; }
    T GetY() const { return this->mY; }
    void SetX(T inX) { this->mX = inX; }
    void SetY(T inY) { this->mY = inY; }
    long Load(FSFile& inFile) { return ee_u2d_point_io(&inFile, &this->mX, std::is_floating_point<T>::value, false); }
    long Save(FSFile& inFile) const { return ee_u2d_point_io(&inFile, const_cast<T*>(&this->mX), std::is_floating_point<T>::value, true); }
    T mX;                                   // +0x00
    T mY;                                   // +0x04
};
#endif
