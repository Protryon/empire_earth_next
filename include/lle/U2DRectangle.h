#ifndef LLE_U2DRECTANGLE_H
#define LLE_U2DRECTANGLE_H
#include <type_traits>
#include "lle/U2DPoint.h"
#include "rust/base/math.h"
template <class T> class U2DRectangle {
public:
    U2DRectangle() : mBottom(0), mLeft(0), mRight(0), mTop(0) {}
    U2DRectangle(T l, T t, T r, T b) : mBottom(b), mLeft(l), mRight(r), mTop(t) {}
    long Load(FSFile& f) { return ee_u2d_rect_io(&f, f.GetIsOpen(), &mBottom, std::is_floating_point<T>::value, false); }
    long Save(FSFile& f) const { return ee_u2d_rect_io(&f, f.GetIsOpen(), const_cast<T*>(&mBottom), std::is_floating_point<T>::value, true); }
    T mBottom, mLeft, mRight, mTop;
};
#endif
