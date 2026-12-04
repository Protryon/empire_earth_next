// EEPlayer.h: EEPlayer, unit groups, tech tree, and player statistics.
#ifndef EE_EEPLAYER_H
#define EE_EEPLAYER_H
#include "lle/GEColor.h"
#include "ee/EECivilization.h"
#include "ee/EEResourceType.h"
#include "ee/EETechTreeTechID.h"
#include "rust/sim/records.h"

class FSFile;
class EEPlayer;
class EEUnit;
typedef EEUnit RTSUnit;

struct EEPlayerRefs : EeUnitsPlayerRefs {
    EEPlayerRefs(const EEPlayer* inPlayer) : EeUnitsPlayerRefs(ee_units_player_refs(inPlayer)) {}
    operator const EeUnitsPlayerRefs*() const { return this; }
};

class EEGroup : public EeUnitsGroup {
public:
    EEGroup() = delete;
    ~EEGroup() = delete;
};
class EESelectedGroup : public EEGroup {};
class EEActiveGroup : public EEGroup {};

extern "C" int32_t ee_gamecpp_tech_host(void* tree, int32_t op, EeTechHostIo* io);
extern "C" void* ee_gamecpp_tech_obj_get(void* tree, long id);

class EETechTreeNode : public EeTechNodeFields {
public:
    EETechTreeNode() = delete;
};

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
    long GetPopulationLimit(long inArg);
    int64_t Dispatch(int32_t inOp, void* inObject, int64_t inA, int64_t inB, bool inBase = false);
    void SetUnitClassMedia(long inUnitClass, long inMediaFlags);
    void UnloadUnitClassMedia(long inUnitClass);
    void LoadUnitClassButtons(long inUnitClass);
    void UnloadUnitClassButtons(long inUnitClass);
    void SetGameResult(long inState);
    RTSUnit* GetUnit(unsigned long inUnitID);
    void SetColor(const GEColor& inColor);
    EETechTree* GetTechTree() const { return this->mTechnologies; }

    EeRtsUnitBucket mUnitBuckets[128] = {};
    EECivilization mCivilization;
    EEPlayerStatistics mSavedGroups;
    EeUnitsPlayerEventList mEvents;
};
typedef EEPlayer RTSPlayer;
#endif
