// EEPlayer.h: EEPlayer, unit groups, tech tree, and player statistics.
// Plain fields and virtual dispatch live in Rust (ee_sim::units, ee_sim::tech, ee_game::gamecpp).
#ifndef EE_EEPLAYER_H
#define EE_EEPLAYER_H

#include <set>
#include <vector>
#include <memory>
#include "lle/GEColor.h"
#include "ee/EECivilization.h"
#include "ee/EEResourceType.h"
#include "rust/sim/records.h"
class FSFile;

class EEPlayer;
struct EEPlayerRefs : EeUnitsPlayerRefs {
    EEPlayerRefs(const EEPlayer* inPlayer) : EeUnitsPlayerRefs(ee_units_player_refs(inPlayer)) {}
    operator const EeUnitsPlayerRefs*() const { return this; }
};
inline long EEPlayerUnits(const EEPlayer* inPlayer, uint32_t inWhat, void* inUnit = NULL, bool inFlag = false, bool inFlag2 = false)
{ return ee_units_player_units(EEPlayerRefs(inPlayer), inWhat, inUnit, inFlag, inFlag2); }

class EEComplexUnit;
typedef struct EeUnitsPatrolGroup EEPPatrolGroup;
class EEUnit;
typedef EEUnit RTSUnit;
template <class T> class U2DPoint; typedef U2DPoint<long> EETileCoordinate;
typedef U2DPoint<long> EETileLocation;
class EEUnitClassUpgrade;

class EEGroup : public EeUnitsGroup {
public:
    EEGroup() = delete;
    EEGroup(const EEGroup&) = delete;
    ~EEGroup() = delete;
    EEPlayer* GetPlayer() const { return static_cast<EEPlayer*>(this->mPlayer); }
};
class EESelectedGroup : public EEGroup {};
class EEActiveGroup : public EEGroup {};

class EETechTreeNode;
class EETechTree;
extern EETechTree gTechTree;
extern "C" int32_t ee_gamecpp_tech_host(void* tree, int32_t op, EeTechHostIo* io);
extern "C" void* ee_gamecpp_tech_obj_get(void* tree, long id);
extern "C" void* ee_gamecpp_tech_tree_player(void* tree);

typedef EeTechNodeDataFields RTSTechTreeNodeData;

class EETechTreeNode : public EeTechNodeFields {
public:
    EETechTreeNode() = delete;
    bool GetIsAvailable() { return this->Walk(EeTechNodeOp::IsAvailable) != 0; }
    bool Contains(long inUnitClass) { return ee_tech_node_classes_contains(this->mData, inUnitClass); }
    int32_t Walk(EeTechNodeOp inOp, long inA = 0, bool inB = false, EEComplexUnit* inUnit = NULL);
};
typedef EETechTreeNode EETechnology;

#include "ee/EETechTreeTechID.h"

class EETechTree : public EeTechTreeFields {
public:
    EETechTree() = delete;
    ~EETechTree() = delete;
    EETechTreeNode* Get(long inID) { return (EETechTreeNode*)ee_gamecpp_tech_obj_get(this, inID); }
    RTSTechTreeNodeData* GetData(long inID) { return this->Get(inID)->mData; }
    EEPlayer* GetPlayer() { return (EEPlayer*)ee_gamecpp_tech_tree_player(this); }
    void ApplySavedState(bool inApplyObsoleted, bool inApplyResearch) { this->Walk(EeTechTreeOp::ApplySavedState, inApplyObsoleted ? 1 : 0, inApplyResearch ? 1 : 0); }
    int32_t Walk(EeTechTreeOp inOp, long inA = 0, long inB = 0, EEComplexUnit* inUnit = NULL) { return ee_tech_walk_tree(this, &ee_gamecpp_tech_host, inOp, this, (int32_t)inA, (int32_t)inB, inUnit); }
};
inline int32_t EETechTreeNode::Walk(EeTechNodeOp inOp, long inA, bool inB, EEComplexUnit* inUnit)
{
    return ee_tech_walk_node(this->mTree, &ee_gamecpp_tech_host, inOp, this->mTree, EeTechNodeRef{this, this, this->mData}, (int32_t)inA, inB, inUnit);
}

class EEPlayerStatistics : public EeUnitsPlayerStatistics {
public:
    EEPlayerStatistics() = delete;
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile);
    void Reset(long inSeries, long inAmount) { this->Record(1, inSeries, inAmount); }
    void Set(long inIndex, long inValue) { this->Record(0, inIndex, inValue); }
    void Record(uint32_t inOp, long inSeries, long inValue) { ee_units_stats_record(this, inOp, inSeries, inValue); }
};

class EEPlayer : public EeUnitsPlayerKind, public EeUnitsRtsPlayerFields, public EeUnitsPlayerSaved, public EeUnitsPlayerFields,
                 public EeUnitsPlayerObjects, public EeUnitsPlayerNames {
public:
    EEPlayer() = delete;
    ~EEPlayer() = delete;
    void AddPendingUnits(bool inKeepID, bool inReleasePending);
    void AddUnit(RTSUnit* inUnit, bool inKeepID) { EEPlayerUnits(this, 0, inUnit, inKeepID); }
    bool IsHuman() const { return this->mKind == EeUnitsPlayerKindTag::Human; }
    long GetPopulationLimit(long inArg);
    int64_t Dispatch(int32_t inOp, void* inObject, int64_t inA, int64_t inB, bool inBase = false);

    void SetUnitClassMedia(long inUnitClass, long inMediaFlags);
    void UnloadUnitClassMedia(long inUnitClass);
    void AddWonder(EEComplexUnit* inUnit, bool inIsLoading) { EEPlayerUnits(this, 7, inUnit, inIsLoading); }
    void LoadUnitClassButtons(long inUnitClass);
    void UnloadUnitClassButtons(long inUnitClass);
    void SetGameResult(long inState);
    const UWideString& GetName() { return this->mName; }
    void AddTribute(long inDirection, long inResource, long inAmount)
    {
        this->mTributes[inDirection * 5 + inResource - 2] += inAmount;
        this->mSavedGroups.Reset((inDirection != 0) + 0x11, inAmount);
    }
    EEUnitClassUpgrade* GetUpgrade(long inUnitClass) { return this->mUnitClassUpgrades[inUnitClass]; }

    RTSUnit* GetUnit(unsigned long inUnitID);
    unsigned long GetPlayerID() { return this->mPlayerID; }
    void SetColor(const GEColor& inColor);
    const GEColor& GetColor() const { return this->mColor; }
    EETechTree* GetTechTree() const { return this->mTechnologies; }

    EeRtsUnitBucket mUnitBuckets[128] = {};
    EECivilization mCivilization;           // +0x468
    EEPlayerStatistics mSavedGroups;        // +0x4a8
    EeUnitsPlayerEventList mEvents;         // +0x918
};
typedef EEPlayer RTSPlayer;

#endif
