// EEInfluenceTable.h
#ifndef EE_EEINFLUENCETABLE_H
#define EE_EEINFLUENCETABLE_H
#include <stdint.h>
#include "rust/sim/cp.h"
#include "lle/U2DRectangle.h"

class EEInfluenceTable {
public:
    EEInfluenceTable(unsigned long inMapSize, unsigned long inNumPlayers)
        : mTable(ee_cp_influence_new((uint32_t)inMapSize, 9, (uint32_t)inNumPlayers)), mRegionSize(9),
          mNumPlayers(inNumPlayers) {}
    ~EEInfluenceTable() { ee_cp_influence_free(this->mTable); }
    long SumOthersValue(unsigned long inPlayer, const U2DRectangle<long>& inRect)
        { return ee_cp_influence_sum(this->mTable, 1, (uint32_t)inPlayer, Rect(inRect)); }
    long SumOthersValueOnTiles(unsigned long inPlayer, const U2DRectangle<long>& inTiles) { return this->SumOthersValue(inPlayer, this->GetRegions(inTiles)); }
    U2DRectangle<long> GetRegions(const U2DRectangle<long>& inTiles)
    {
        U2DRectangle<long> theRegions;
        theRegions.mBottom = inTiles.mBottom / this->mRegionSize;
        theRegions.mLeft = inTiles.mLeft / this->mRegionSize;
        theRegions.mRight = inTiles.mRight / this->mRegionSize;
        theRegions.mTop = inTiles.mTop / this->mRegionSize;
        return theRegions;
    }

    EeCpInfluence* mTable;                  // the Rust table
    long mRegionSize;                       // tiles per region side (the callers divide tile coordinates by it)
    unsigned long mNumPlayers;              // (ctor argument 2)

private:
    static EeCpRect Rect(const U2DRectangle<long>& inRect)
    {
        EeCpRect theRect = {(int32_t)inRect.mLeft, (int32_t)inRect.mTop, (int32_t)inRect.mRight, (int32_t)inRect.mBottom};
        return theRect;
    }
    EEInfluenceTable(const EEInfluenceTable&);
    EEInfluenceTable& operator=(const EEInfluenceTable&);
};
#endif
