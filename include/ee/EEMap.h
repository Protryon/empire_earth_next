// EEMap.h: EETile, EETUnitList, and EEMap (plain fields in Rust records EeUnits*MapFields / EeMapObjects).
#ifndef EE_EEMAP_H
#define EE_EEMAP_H
#include <vector>
#include "rust/sim/records.h"
#include "rust/game/rts.h"
#include "lle/GETerrainMesh.h"

class EEDoppelganger;
class EEPlayer;
class EEUnit;

struct EETUnitList {
    EETUnitList() : mUnit(NULL), mNext(NULL) {}
    EEUnit* mUnit;
    EETUnitList* mNext;
};
typedef EETUnitList RTSTileUnitNode;

class EETile {
public:
    EETile() : mTerrainType(0), mUnits(NULL), mHeight(0.0f), mAIValue(false) {}
    ~EETile() { ee_rts_tile_remove_all_units(this); }
    unsigned long GetVisibility(unsigned long inPlayerID) const { return (this->mVisibility[inPlayerID >> 1] >> ((inPlayerID & 1) << 4)) & 0xff; }
    void AddDoppelganger(EEDoppelganger* inDoppelganger) { this->mDoppelgangers.push_back(inDoppelganger); }
    bool IsSeenBy(EEPlayer* inPlayer);

    long mTerrainType;
    RTSTileUnitNode* mUnits;
    uint32_t* mVisibility;
    float mHeight;
    signed char mAIValue;
    std::vector<EEDoppelganger*> mDoppelgangers;
};
typedef EETile EEMapTile;

class EEMap : public EeUnitsRtsMapFields, public EeUnitsMapFields, public EeMapObjects {
public:
    EEMap();
    EEMap(long inWidth, long inHeight, unsigned long inPlayerCount, long inTerrain);
    ~EEMap();
};

#include "rust/sim/game_ids.h"
#endif
