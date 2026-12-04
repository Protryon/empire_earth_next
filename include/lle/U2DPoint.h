#ifndef LLE_U2DPOINT_H
#define LLE_U2DPOINT_H
#include <type_traits>
#include "rust/base/math.h"
template <class T> class U2DPoint {
public:
    U2DPoint() : mX(0), mY(0) {}
    U2DPoint(const T& x, const T& y) : mX(x), mY(y) {}
    bool operator!=(const U2DPoint& p) const { return mX != p.mX || mY != p.mY; }
    T GetX() const { return mX; }
    T GetY() const { return mY; }
    void SetX(T x) { mX = x; }
    void SetY(T y) { mY = y; }
    long Load(FSFile& f) { return ee_u2d_point_io(&f, &mX, std::is_floating_point<T>::value, false); }
    long Save(FSFile& f) const { return ee_u2d_point_io(&f, const_cast<T*>(&mX), std::is_floating_point<T>::value, true); }
    T mX, mY;
};
#endif
