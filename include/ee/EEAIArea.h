// EEAIArea.h: base AI map area (hull/bounds in Rust record EeAStarAreaRecord, sparse tiles in mTiles).
#ifndef EE_EEAIAREA_H
#define EE_EEAIAREA_H

#include <stddef.h>
#include "rust/sim/records.h"
#include "rust/sim/astar.h"
#include "lle/U2DSparseArray.h"
#include "lle/U2DRectangle.h"
#include "rust/sim/game_ids.h"

class EEAIArea : private EeAStarAreaRecord {
public:
    const U2DSparseArrayPointContainer& GetTileSet() const { return this->mTiles; }
    EeAStarAreaRecord* AreaRecord() { return this; }
private:
    U2DSparseArrayPointContainer mTiles;
};

static_assert(sizeof(EeHullRect) == sizeof(U2DRectangle<long>) && offsetof(EeHullRect, bottom) == 0
              && offsetof(EeHullRect, left) == sizeof(long) && offsetof(EeHullRect, right) == 2 * sizeof(long)
              && offsetof(EeHullRect, top) == 3 * sizeof(long), "EeHullRect");
static_assert(sizeof(EeHullPoint) == sizeof(U2DPoint<long>) && offsetof(EeHullPoint, y) == sizeof(long), "EeHullPoint");

#endif
