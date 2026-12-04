// EEAIArea.h: base AI map area (hull/bounds in Rust record EeAStarAreaRecord, sparse tiles in mTiles).
#ifndef EE_EEAIAREA_H
#define EE_EEAIAREA_H

#include <stddef.h>
#include <vector>
#include "rust/sim/records.h"
#include "rust/sim/astar.h"
#include "ee/EEAIListView.h"
#include "lle/U2DSparseArray.h"
#include "lle/U2DRectangle.h"
#include "rust/sim/game_ids.h"

class EEAIArea : private EeAStarAreaRecord {
public:
    EEAIArea() { ee_astar_area_init(this); this->area_type = kAIAreaNone; }
    ~EEAIArea() { ee_astar_area_free(this); }
    U2DPoint<long> GetClosestPoint(const U2DPoint<long>& inPoint) { return this->mTiles.GetClosestPoint(inPoint); }
    bool Contains(const U2DPoint<long>& inPoint) { return this->HullContains(inPoint) && this->mTiles.Contains(inPoint); }
    void GetTiles(std::vector<U2DPoint<long> >& outTiles) { ee_astar_area_get_tiles(this, outTiles.size(), &outTiles, EEAIPushPoint); }

    U2DSparseArrayPointContainer& GetTileSet() { return this->mTiles; }
    const U2DSparseArrayPointContainer& GetTileSet() const { return this->mTiles; }
    const U2DPoint<long>& GetHullCenter() const { return reinterpret_cast<const U2DPoint<long>&>(this->hull_center); }
    bool HullContains(const U2DPoint<long>& inPoint) { return ee_astar_area_hull_contains(this, EEAIArea::HullPoint(inPoint)); }
    unsigned long GetHullPointCount() const { return (unsigned long)EEAIListView<U2DPoint<long> >(ee_astar_area_hull_points, static_cast<const EeAStarAreaRecord*>(this)).size(); }
    const U2DPoint<long>* GetHullPointData() const
        { return EEAIListView<U2DPoint<long> >(ee_astar_area_hull_points, static_cast<const EeAStarAreaRecord*>(this)).begin(); }
    const U2DPoint<long>& GetHullPoint(long inIndex) const { return this->GetHullPointData()[inIndex]; }
    EeAStarAreaRecord* AreaRecord() { return this; }

protected:
    static EeHullPoint HullPoint(const U2DPoint<long>& inPoint) { EeHullPoint thePoint = {inPoint.mX, inPoint.mY}; return thePoint; }
    static U2DPoint<long> PointOf(const EeHullPoint& inPoint) { return U2DPoint<long>(inPoint.x, inPoint.y); }

private:
    EEAIArea(const EEAIArea&);
    EEAIArea& operator=(const EEAIArea&);

    U2DSparseArrayPointContainer mTiles;
};

static_assert(sizeof(EeHullRect) == sizeof(U2DRectangle<long>) && offsetof(EeHullRect, bottom) == 0
              && offsetof(EeHullRect, left) == sizeof(long) && offsetof(EeHullRect, right) == 2 * sizeof(long)
              && offsetof(EeHullRect, top) == 3 * sizeof(long), "EeHullRect");
static_assert(sizeof(EeHullPoint) == sizeof(U2DPoint<long>) && offsetof(EeHullPoint, y) == sizeof(long), "EeHullPoint");

#endif
