#ifndef LLE_U2DSPARSEARRAY_H
#define LLE_U2DSPARSEARRAY_H
#include <stdint.h>
#include "lle/U2DPoint.h"
#include "rust/base/sparse.h"
class LLE_API U2DSparseArrayPointContainer {
public:
    U2DSparseArrayPointContainer() : mPoints(ee_sparse_new()) {}
    U2DSparseArrayPointContainer(const U2DSparseArrayPointContainer& c) : mPoints(ee_sparse_clone(c.mPoints)) {}
    ~U2DSparseArrayPointContainer() { ee_sparse_free(mPoints); }
    bool Contains(const U2DPoint<long>& p) const { return ee_sparse_contains(mPoints, (int32_t)p.mX, (int32_t)p.mY); }
    U2DPoint<long> GetClosestPoint(const U2DPoint<long>& p) { EePoint q = ee_sparse_closest_point(mPoints, (int32_t)p.mX, (int32_t)p.mY); return U2DPoint<long>(q.x, q.y); }
    long Size() const { return ee_sparse_size(mPoints); }
    EeSparseArray* const* GetHandleSlot() const { return &mPoints; }
    EeSparseArray* mPoints;
};
static_assert(sizeof(EePoint) == 8 && sizeof(U2DPoint<long>) == 2 * sizeof(long), "EePoint & U2DPoint<long>");
#endif
