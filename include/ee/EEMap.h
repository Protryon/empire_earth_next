// EEMap.h: EETile, EETUnitList, and EEMap (plain fields in Rust records EeUnits*MapFields / EeMapObjects).
#ifndef EE_EEMAP_H
#define EE_EEMAP_H

#include <vector>
#include "lle/U2DRectangle.h"
#include "lle/GEColor.h"
#include "ee/EESightCapture.h"
#include "rust/sim/records.h"
#include "rust/game/rts.h"
#include "lle/GETerrainMesh.h"

class EEDoppelganger;
class EEPlayer;
template <class T> class U2DPoint;
typedef U2DPoint<long> EETileLocation;
class GE3DPoint;
class EEMap;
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
    ~EETile() { this->RemoveAllUnits(); }
    RTSTileUnitNode* AddUnit(EEUnit* inUnit, RTSTileUnitNode* inNext) { return (RTSTileUnitNode*)ee_rts_tile_add_unit(inUnit, inNext); }
    void RemoveAllUnits() { ee_rts_tile_remove_all_units(this); }
    void RemoveUnit(EEUnit* inUnit) { ee_rts_tile_remove_unit(this, inUnit); }
    unsigned long GetVisibility(unsigned long inPlayerID) const
    {
        return (this->mVisibility[inPlayerID >> 1] >> ((inPlayerID & 1) << 4)) & 0xff;
    }
    float GetHeight() const { return this->mHeight; }
    void AddDoppelganger(EEDoppelganger* inDoppelganger) { this->mDoppelgangers.push_back(inDoppelganger); }
    static void ReleaseUnitListPool() { ee_rts_tile_release_pool(); }
    static void SetUnitListPoolSize(unsigned long inChunkSize, unsigned long inMaxChunks) { ee_rts_tile_set_pool_size(inChunkSize, inMaxChunks); }
    bool IsVisibleTo(EEPlayer* inPlayer);
    unsigned long GetNumDoppelgangers() const { return this->mDoppelgangers.size(); }
    EEDoppelganger* GetDoppelganger(unsigned long inIndex) { return this->mDoppelgangers[inIndex]; }
    bool IsSeenBy(EEPlayer* inPlayer);

    long mTerrainType;                              // +0x04
    RTSTileUnitNode* mUnits;                        // +0x08
    uint32_t* mVisibility;                          // +0x0c
    float mHeight;                                  // +0x10
    signed char mAIValue;                           // +0x14
    std::vector<EEDoppelganger*> mDoppelgangers;    // +0x18
};
typedef EETile EEMapTile;

class EEMap : public EeUnitsRtsMapFields, public EeUnitsMapFields, public EeMapObjects {
public:
    EEMap();
    EEMap(long inWidth, long inHeight, unsigned long inPlayerCount, long inTerrain);
    long Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile);
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile);
    ~EEMap();

    EEMapTile* GetTile(unsigned long inX, unsigned long inY)
    {
        return inX < this->mSize && inY < this->mSize ? this->mTiles[inY * this->mSize + inX] : 0;
    }
    long GetSize() const { return this->mSize; }
    EEMapTile* GetClosestTile(GE3DPoint* inPoint, long* ioX, long* ioY) { this->mTerrainMesh->GetClosestTile(*inPoint, *ioX, *ioY); return this->GetTile(*ioX, *ioY); }
    float GetHeight(const GE3DPoint& inPoint) { return this->mTerrainMesh->GetMeshZ(inPoint.GetX(), inPoint.GetY()); }
    void GetGroundPoint(const GE3DPoint& inPoint, GE3DPoint& outPoint);
};

#include "rust/sim/game_ids.h"

#endif
