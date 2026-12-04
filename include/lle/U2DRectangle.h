#ifndef LLE_U2DRECTANGLE_H
#define LLE_U2DRECTANGLE_H
#include "lle/U2DPoint.h"
template <class T> class U2DRectangle {
public:
    U2DRectangle() : mBottom(0), mLeft(0), mRight(0), mTop(0) {}
    U2DRectangle(T l, T t, T r, T b) : mBottom(b), mLeft(l), mRight(r), mTop(t) {}
    T mBottom, mLeft, mRight, mTop;
};
#endif
