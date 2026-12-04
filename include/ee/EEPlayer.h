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
};
typedef EETechTreeNode EETechnology;

#include "ee/EETechTreeTechID.h"

class EETechTree : public EeTechTreeFields {
public:
    EETechTree() = delete;
    ~EETechTree() = delete;
    EETechTreeNode* Get(long inID) { return (EETechTreeNode*)ee_gamecpp_tech_obj_get(this, inID); }
};

class EEPlayerStatistics : public EeUnitsPlayerStatistics {
public:
    EEPlayerStatistics() = delete;
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile);
};

class EEPlayer : public EeUnitsPlayerKind, public EeUnitsRtsPlayerFields, public EeUnitsPlayerSaved, public EeUnitsPlayerFields,
                 public EeUnitsPlayerObjects, public EeUnitsPlayerNames {
public:
    EEPlayer() = delete;
    ~EEPlayer() = delete;
    void AddPendingUnits(bool inKeepID, bool inReleasePending);
    bool IsHuman() const { return this->mKind == EeUnitsPlayerKindTag::Human; }
    long GetPopulationLimit(long inArg);
    int64_t Dispatch(int32_t inOp, void* inObject, int64_t inA, int64_t inB, bool inBase = false);

    void SetUnitClassMedia(long inUnitClass, long inMediaFlags);
    void UnloadUnitClassMedia(long inUnitClass);
    void LoadUnitClassButtons(long inUnitClass);
    void UnloadUnitClassButtons(long inUnitClass);
    void SetGameResult(long inState);
    const UWideString& GetName() { return this->mName; }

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
