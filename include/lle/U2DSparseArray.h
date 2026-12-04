// C:\EEX\Low-Level Engine\Utilities\U2DSparseArray.h (RECONSTRUCTION). Requires lle/LowLevelEngine.h.
#ifndef LLE_U2DSPARSEARRAY_H
#define LLE_U2DSPARSEARRAY_H
#include <stdint.h>
#include "lle/U2DPoint.h"
#include "rust/base/sparse.h"
class LLE_API U2DSparseArrayPointContainer {   // was sizeof 0x1c (vptr, the column array, offset, count)
public:
    U2DSparseArrayPointContainer() : mPoints(ee_sparse_new()) {}
    U2DSparseArrayPointContainer(const U2DSparseArrayPointContainer& inContainer)
        : mPoints(ee_sparse_clone(inContainer.mPoints))
    {
    }
    ~U2DSparseArrayPointContainer() { ee_sparse_free(this->mPoints); }
    bool Contains(const U2DPoint<long>& inPoint) const { return ee_sparse_contains(this->mPoints, (int32_t)inPoint.mX, (int32_t)inPoint.mY); }
    U2DPoint<long> GetClosestPoint(const U2DPoint<long>& inPoint)
    {
        return Point(ee_sparse_closest_point(this->mPoints, (int32_t)inPoint.mX, (int32_t)inPoint.mY));
    }
    long Size() const { return ee_sparse_size(this->mPoints); }
    EeSparseArray* const* GetHandleSlot() const { return &this->mPoints; }
    static U2DPoint<long> Point(EePoint inPoint) { return U2DPoint<long>(inPoint.x, inPoint.y); }
    EeSparseArray* mPoints;                 // the points (ee_sparse_new)
};
static_assert(sizeof(EePoint) == 8, "EePoint");
static_assert(sizeof(U2DPoint<long>) == 2 * sizeof(long), "a U2DPoint<long> is two longs (ee_sparse_points_into)");
#endif
