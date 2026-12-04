// EEPathManager.h: gPathManager (backed by Rust ee_sim::astar::pm).
#ifndef EE_EEPATHMANAGER_H
#define EE_EEPATHMANAGER_H

#include <vector>
#include <initializer_list>
#include <stdint.h>
#include "ee/EEAIListView.h"
#include "rust/sim/astar.h"
#include "rust/game/path_host.h"

struct EECPASGFlags;
template <class T> class U2DPoint; typedef U2DPoint<long> EETileCoordinate;
class EEAutoPathRequest;
class EEComplexUnit;
class EEMap;
template <class T> class U2DRectangle;
typedef U2DRectangle<long> EEAIAStarBounds;
struct EeAStarModifier;
struct EePathManager;

inline void EEPathPushTile(void* inList, int32_t inX, int32_t inY)
    { static_cast<std::vector<U2DPoint<long> >*>(inList)->push_back(U2DPoint<long>(inX, inY)); }

class EEPathManager {
public:
    EEPathManager() : mRust(ee_path_manager_new(ee_game_path_host, this)), mLC8(5) {}
    ~EEPathManager() { this->mRust = ee_path_manager_destroy(this->mRust); }
    void CancelAutoPathRequest(EEAutoPathRequest* inRequest) { this->Call(8, H(inRequest)); }
    EEAutoPathRequest* RequestPath(unsigned long inPlayerID, const EETileCoordinate& inFrom, const EETileCoordinate& inTo,
                                   EECPASGFlags* inFlags, long inType, long inRevs, EeAStarModifier* inModifier, bool inUnlimitedRevs)
        { return reinterpret_cast<EEAutoPathRequest*>(this->Call(14, H(inFlags), H(inModifier),
              {(int64_t)inPlayerID, inFrom.mX, inFrom.mY, inTo.mX, inTo.mY, inType, inRevs, inUnlimitedRevs})); }
    void FindPath(EEComplexUnit* inUnit, EEMap* inMap, const U2DPoint<long>& inFrom, const U2DPoint<long>& inTo,
                  const EEAIAStarBounds& inBounds, std::vector<U2DPoint<long> >& outPath, long inType, long inRevs,
                  EeAStarModifier* inModifier, std::vector<U2DPoint<long> >* outVisited)
        { ee_path_find_path_into(this->mRust, H(inUnit), H(inMap), reinterpret_cast<const EeHullPoint*>(&inFrom), reinterpret_cast<const EeHullPoint*>(&inTo), reinterpret_cast<const EeHullRect*>(&inBounds), inType, inRevs, H(inModifier), &outPath, outVisited, EEPathPushTile, EEAIClearList<std::vector<U2DPoint<long> > >); }
    void CancelPaths(EEComplexUnit* inUnit, bool inAutoPaths) { this->Call(7, H(inUnit), 0, {inAutoPaths}); }
    int64_t Call(int32_t inWhat, uint64_t inH0 = 0, uint64_t inH1 = 0, std::initializer_list<int64_t> inValues = {},
                 int64_t* outValues = NULL)
        { return ee_path_manager_call_values(this->mRust, inWhat, inH0, inH1, inValues.begin(), inValues.size(), outValues); }

    static uint64_t H(const void* inObject) { return (uint64_t)(uintptr_t)inObject; }

    EePathManager* mRust;
    long mLC8;
};

extern EEPathManager gPathManager;

#endif
