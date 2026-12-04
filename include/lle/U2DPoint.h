// Low-Level Engine U2DPoint header, as seen by its includers. Inferred: only what an includer's codegen
// proves. Requires lle/LowLevelEngine.h.
#ifndef LLE_U2DPOINT_H
#define LLE_U2DPOINT_H

// LLE exports use U2DPoint<long> (?$U2DPoint@J@@) and U2DPoint<float>; no member is exported (all inline).
// Default.dll EEClumps keeps a vector<U2DPoint<long> > (8-byte elements, x then y, trivial dtor: 0x8e6d).
#include "rust/base/math.h"   // GetLineTiles, the file forms
#include <type_traits>

template <class T> class U2DPoint {
public:
    U2DPoint() : mX(0), mY(0) {}           // zero-filled: GETerrainMesh.cpp static arrays 0x1002c1ba (and dword, 0),
                                            // AddDenormalizedPointToList 0x1002ab5d (U2DPoint<float>: fldz)
#ifdef LLE_EXE_HEADERS   // the exe's U2DPoint.h takes the coordinates by const reference (AddGraphSeries 0x2764e0
                         // loads the first argument first through both element addresses). The engine and
                         // Default.dll views keep by-value (each loses a row)
    U2DPoint(const T& inX, const T& inY) : mX(inX), mY(inY) {}
#else
    U2DPoint(T inX, T inY) : mX(inX), mY(inY) {}
#endif
#if defined(LOWLEVELENGINE_EXPORTS) || defined(LLE_EXE_HEADERS)
    // exe view too (owner decision, net +32 exact with 18 known regressions: the returned U2DPoint is then built in
    // place, U2DRectangle<T>::GetClosestPoint 0x80347/0x1f056a).
    // Inferred engine-only: GETerrainMesh.cpp's static U2DPoint<long>[2] arrays register an (empty) atexit dtor
    // (0x1002c1d0/0x1002c1dc), so the engine's header declares one; Default.dll's units match only without it
    // (775 -> 772 exact), i.e. the plug-in was built against a header without the dtor.
    ~U2DPoint() {}
#endif
    // Engine template members (instantiated by GETerrainMesh.cpp's U2DPolygon<float> code). (provisional names)
    bool operator<(const U2DPoint& inPoint) const   // 0x10031459: lower y first, then larger x (through the accessors:
                                                    // refused inline at direct sites, fld;fld;fcompp loads)
        { return GetY() < inPoint.GetY() || (GetY() == inPoint.GetY() && GetX() > inPoint.GetX()); }
    bool operator==(const U2DPoint& inPoint) const { return this->mX == inPoint.mX && this->mY == inPoint.mY; }
    bool operator!=(const U2DPoint& inPoint) const { return this->mX != inPoint.mX || this->mY != inPoint.mY; }
    T GetX() const { return this->mX; }
    T GetY() const { return this->mY; }
    void SetX(T inX) { this->mX = inX; }
    void SetY(T inY) { this->mY = inY; }
    // each difference written out twice (a squaring macro's shape): the one form that gives both the float copy
    // (GETerrainMesh.cpp 0x1002fe6c: y difference first, the squares from st0/st2) and the long copy
    // (U2DSparseArray.cpp 0x10055899: x and y kept in eax/edx, inPoint in esi)
    T DistanceToSquared(const U2DPoint& inPoint) const
        { return (this->mX - inPoint.GetX()) * (this->mX - inPoint.GetX()) + (this->mY - inPoint.GetY()) * (this->mY - inPoint.GetY()); }
    // x and y from (to) an open file, each through its typed call; kErrorNotOpen when it is not open, else the first
    // error (ee_base math u2d.rs; T is long or float)
    long Load(FSFile& inFile) { return ee_u2d_point_io(&inFile, &this->mX, std::is_floating_point<T>::value, false); }
    long Save(FSFile& inFile) const { return ee_u2d_point_io(&inFile, const_cast<T*>(&this->mX), std::is_floating_point<T>::value, true); }

    T mX;                                   // +0x00
    T mY;                                   // +0x04
};

#endif
