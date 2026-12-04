// EEAIContinentManager.h: gContinentManager (backed by Rust ee_sim::astar::cm).
#ifndef EE_EEAICONTINENTMANAGER_H
#define EE_EEAICONTINENTMANAGER_H

#include <vector>
#include "ee/EEAreaUtilities.h"
#include "ee/EEAIListView.h"
#include "rust/sim/records.h"
#include "rust/sim/astar.h"

class EEUnit;
template <class T> class U2DPoint;
typedef U2DPoint<long> EETileLocation;
class EEAIArea;
class EEAIContinent;
class EEMap;
class URandom;

class EEAIContinentManager;
extern EEAIContinentManager gContinentManager;

class EEAIContinentManager {
public:
    EEAIContinentManager() { ee_astar_cm_init(&this->mRecord); ee_astar_world_view_set_manager(&this->mRecord); }
    ~EEAIContinentManager() { ee_astar_cm_destroy(&gContinentManager.mRecord, &this->mRecord); }
    long GetLargestContinent(long inKind) { return ee_astar_cmq_largest_continent(&this->mRecord, inKind); }
    unsigned short GetContinentID(long inX, long inY) const { return ee_astar_cm_continent_id_at(&this->mRecord, inX, inY); }
    bool CanGetTo(EEUnit* inUnit, long inX, long inY) { return ee_astar_cm_can_get_to((uint64_t)(uintptr_t)inUnit, inX, inY); }
    void Clear(EEMap* inMap) { ee_astar_cm_clear_world(&this->mRecord, (uint64_t)(uintptr_t)inMap); }
    void BuildRegions(EEMap* inMap) { ee_astar_cm_build_regions_world(&this->mRecord, (uint64_t)(uintptr_t)inMap); }
    EEAIArea* GetRandomContinent(unsigned char inKind, URandom& inRandom)
        { return (EEAIArea*)(uintptr_t)ee_astar_cmq_random_area(&this->mRecord, true, inKind, (uint64_t)(uintptr_t)&inRandom, 0); }
    void GetContinentTiles(unsigned short inID, std::vector<U2DPoint<long> >& outTiles) const
        { ee_astar_cmq_continent_tiles(&this->mRecord, inID, EEAIHullPoints(outTiles), outTiles.size(), &outTiles, EEAIClearList<std::vector<U2DPoint<long> > >, EEAIPushPoint); }
    void GetContinentCenter(unsigned short inID, U2DPoint<long>& outPoint)
        { *reinterpret_cast<EeHullPoint*>(&outPoint) = ee_astar_cmq_continent_center(&this->mRecord, inID); }
    EEAIArea* GetRandomArea(long inKind, URandom& inRandom, unsigned short inContinent)
        { return (EEAIArea*)(uintptr_t)ee_astar_cmq_random_area(&this->mRecord, false, inKind, (uint64_t)(uintptr_t)&inRandom, inContinent); }

    EeAStarCmRecord mRecord;
    template <class T> EEAIHandleView<T> Table(EeAStarCmTable inTable) const { return EEAIHandleView<T>(ee_astar_cm_table, &this->mRecord, inTable); }
    EEAIHandleView<EEAIContinent> GetContinents() const { return this->Table<EEAIContinent>(EeAStarCmTable::Continents); }
    template <class P> static const EeHullPoint* EEAIHullPoints(const std::vector<P>& inPoints)
        { return inPoints.empty() ? NULL : reinterpret_cast<const EeHullPoint*>(&inPoints[0]); }
};

#endif
