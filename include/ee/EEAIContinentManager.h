// C:\EEX\Empire Earth\...\EEAIContinentManager.h (RECONSTRUCTION; file path inferred). The AI's continent map (RTTI
// EEAIContinentManager, no bases; vtable 0x43a210, one slot ??_G 0x1f103; sizeof 0x150; EEAIContinentManager.cpp around
// 0x1ef6b..0x2a246 per analysis/exe/unitmap.txt). Ctor 0x1ef6b,
// dtor 0x1f11f (calls 0x1ef12 first, then the members' dtors). The game's instance gContinentManager sits at 0x530bf0
// (324 references; gWorld follows at 0x530d40). It owns every AI area: the seven area vectors hold the objects by id
// (DeleteAll-style template helpers 0x2676e..0x2688e call each element's ??_G), mAreas maps every area's serial
// (EEAIArea +0x60) to it. Element classes from the vtable/ctor of the objects stored (ctor stores of their id fields,
// the dynamic_cast in 0x1f3a0). Member and method names are provisional unless a comment names the evidence.
// Proven (verify --symbol): the inlines 0x60ef/0x60c7/0x60b4 bind_only
// 100 (const members; 0x60b4 copies y then x into locals); ctor 0x1ef6b instruction-identical (init list + the
// mNextIDs zero loop; only ICF aliases _Tree_val/vector<long>::_Buy differ), dtor 0x1f11f the same (ICF _Tidy aliases);
// GetContinentByID 0x26fdd, ClearChecksum 0x1f863, AllocateTileValues 0x1f813 exact; GetContinentAt(EEUnit*) 0x22658,
// GetArea 0x26fb3, NewPathAreaID 0x22a70, AddArea 0x26f8d bind_only 100.
// Includes ee/EEAreaUtilities.h itself (EETileCoordinate: the inline 0x60b4 reads it).
#ifndef EE_EEAICONTINENTMANAGER_H
#define EE_EEAICONTINENTMANAGER_H

#include <map>
#include <vector>

#include "ee/EEAreaUtilities.h"
#include "ee/EEAIListView.h"
#include "rust/sim/records.h"
#include "rust/sim/astar.h"         // EeAStarCmRecord

class EEUnit;
template <class T> class U2DPoint;
typedef U2DPoint<long> EETileLocation;   // ee/EETileLocation.h (the four area lookups)
class EEAIArea;
class EEAIContinent;
class EEAIForest;
class EEAIPathArea;
class EEMap;
class URandom;

class EEAIContinentManager;
extern EEAIContinentManager gContinentManager;

class EEAIContinentManager {
public:
    // 0x1ef6b (Empire Earth.cpp's chain): an empty continent manager, no grids, every id and counter at 0 (the record:
    // ee_sim::astar cm.rs), the record the A* views read (world_view.rs); its host is ee_game continent_host.rs
    EEAIContinentManager() { ee_astar_cm_init(&this->mRecord); ee_astar_world_view_set_manager(&this->mRecord); }
    // dtor 0x1f11f (??_G 0x1f103; player/tech round 9: no vtable, the global is never deleted through a base)
    ~EEAIContinentManager() { ee_astar_cm_destroy(&gContinentManager.mRecord, &this->mRecord); }
    long GetLargestContinent(long inKind) { return ee_astar_cmq_largest_continent(&this->mRecord, inKind); }   // 0x22952 (ret 4; EECPExplorationManager 0x7edf7 with 2 and 4) (provisional name)

    // 0x60ef: the continent id of tile (inX, inY): 0 off the map; mContinentIDs[inX * mWidth + inY], or the slow
    // FindContinentID while the grid is not built
    unsigned short GetContinentID(long inX, long inY) const { return ee_astar_cm_continent_id_at(&this->mRecord, inX, inY); }

    // 0x21fff: inUnit can reach tile (inX, inY) (EEComplexUnit::IsOnOtherContinent for class flag 1) (provisional name)
    bool CanGetTo(EEUnit* inUnit, long inX, long inY) { return ee_astar_cm_can_get_to((uint64_t)(uintptr_t)inUnit, inX, inY); }   // cm_unit.rs
    EEAIPathArea* GetPathAreaAt(const EETileLocation& inTile)
        { return (EEAIPathArea*)(uintptr_t)ee_astar_cmq_area_at(&this->mRecord, 3, inTile.mX, inTile.mY); }
    // Marks the manager as clearing, resets it, frees its grids and rebuilds the continents and hills of inMap (Rust:
    // cm_passes.rs, with the world's influence region size)
    void Clear(EEMap* inMap) { ee_astar_cm_clear_world(&this->mRecord, (uint64_t)(uintptr_t)inMap); }
    // 0x24a24 (after Clear; resets mClearing; provisional name): the AI regions of inMap (Rust: cm_passes.rs, cm_inline.rs)
    void BuildRegions(EEMap* inMap) { ee_astar_cm_build_regions_world(&this->mRecord, (uint64_t)(uintptr_t)inMap); }
    // 0x22dc8 (ret 8): a random area of kind inKind (EEHerd 0xa4aa2: 5) (provisional name)
    EEAIArea* GetRandomContinent(unsigned char inKind, URandom& inRandom)
        { return (EEAIArea*)(uintptr_t)ee_astar_cmq_random_area(&this->mRecord, true, inKind, (uint64_t)(uintptr_t)&inRandom, 0); }
    EEAIForest* GetForestAt(const EETileLocation& inTile) { return (EEAIForest*)(uintptr_t)ee_astar_cmq_area_at(&this->mRecord, 1, inTile.mX, inTile.mY); }
    // inline: the forest id at inTile, 0 if none (COMDAT 0x225272; defined in its only user EEUGGather.cpp, where
    // EEAIForest is complete) (provisional name)
    unsigned short GetForestIDAt(const EETileLocation& inTile);
    // 0x22635 (const-shaped: lea; mov): the tiles of continent inID (provisional name)
    void GetContinentTiles(unsigned short inID, std::vector<U2DPoint<long> >& outTiles) const
        { ee_astar_cmq_continent_tiles(&this->mRecord, inID, EEAIHullPoints(outTiles), outTiles.size(), &outTiles, EEAIClearList<std::vector<U2DPoint<long> > >, EEAIPushPoint); }
    // 0x21e80: like GetConnectedIDs for another id list (EEUCTransport::ContinentsConnect; provisional name)
    void GetAdjacentIDs(std::vector<unsigned short>& outIDs, unsigned short inID)
        { ee_astar_cmq_adjacent_ids_into(&this->mRecord, inID, false, &outIDs, EEAIResizeIDs, EEAIIDsData); }
    bool HasShoreTile(const std::vector<U2DPoint<long> >& inTiles) const
        { return ee_astar_cmq_has_shore_tile(&this->mRecord, EEAIHullPoints(inTiles), inTiles.size()); }
    bool InSameArea(const std::vector<EETileCoordinate>& inTiles, long inKind)
        { return ee_astar_cmq_in_same_area(&this->mRecord, EEAIHullPoints(inTiles), inTiles.size(), inKind); }
    void GetContinentCenter(unsigned short inID, U2DPoint<long>& outPoint)
        { *reinterpret_cast<EeHullPoint*>(&outPoint) = ee_astar_cmq_continent_center(&this->mRecord, inID); }
    EEAIArea* GetRandomArea(long inKind, URandom& inRandom, unsigned short inContinent)
        { return (EEAIArea*)(uintptr_t)ee_astar_cmq_random_area(&this->mRecord, false, inKind, (uint64_t)(uintptr_t)&inRandom, inContinent); }

    // New (port): the members are Rust's (ee_sim::astar cm.rs, EeAStarCmRecord): the counters, the sector grid (was
    // EEAIPathSectorRegionInformation, +0xdc) and the grids' pointers are the record, its scalars at fixed addresses
    // (Empire Earth.cpp's aliases); the tables behind it: the serial table (was mAreas +0x04), the objects by id of
    // the eight kinds (mContinents +0x3c, mPathSectors +0x4c, mPathSubSectors +0x5c, mForests +0x6c, mPathAreas
    // +0x7c, mHills +0x8c, mChokePoints +0x9c, mRectangleAreas +0xac), the pending sector tiles (mSectorTiles +0x10),
    // the shore lists (+0x1c, +0x2c) and the free ids (+0xbc, +0xcc)
    EeAStarCmRecord mRecord;
    template <class T> EEAIHandleView<T> Table(EeAStarCmTable inTable) const { return EEAIHandleView<T>(ee_astar_cm_table, &this->mRecord, inTable); }
    EEAIHandleView<EEAIContinent> GetContinents() const { return this->Table<EEAIContinent>(EeAStarCmTable::Continents); }
    EEAIHandleView<EEAIForest> GetForests() const { return this->Table<EEAIForest>(EeAStarCmTable::Forests); }
    template <class P> static const EeHullPoint* EEAIHullPoints(const std::vector<P>& inPoints)
        { return inPoints.empty() ? NULL : reinterpret_cast<const EeHullPoint*>(&inPoints[0]); }
};

#endif
