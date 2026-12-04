// EEPlayer.h: EEPlayer, unit groups, tech tree, and player statistics.
#ifndef EE_EEPLAYER_H
#define EE_EEPLAYER_H
#include "lle/GEColor.h"
#include "ee/EECivilization.h"
#include "ee/EEResourceType.h"
#include "ee/EETechTreeTechID.h"
#include "rust/sim/records.h"

class EEPlayer;
class EEUnit;
typedef EEUnit RTSUnit;

class EEGroup : public EeUnitsGroup {
public:
    EEGroup() = delete;
    ~EEGroup() = delete;
};
class EESelectedGroup : public EEGroup {};
class EEActiveGroup : public EEGroup {};

extern "C" int32_t ee_gamecpp_tech_host(void* tree, int32_t op, EeTechHostIo* io);

class EETechTreeNode : public EeTechNodeFields {
public:
    EETechTreeNode() = delete;
};

class EETechTree : public EeTechTreeFields {
public:
    EETechTree() = delete;
    ~EETechTree() = delete;
};

class EEPlayerStatistics : public EeUnitsPlayerStatistics {
public:
    EEPlayerStatistics() = delete;
};

class EEPlayer : public EeUnitsPlayerKind, public EeUnitsRtsPlayerFields, public EeUnitsPlayerSaved, public EeUnitsPlayerFields,
                 public EeUnitsPlayerObjects, public EeUnitsPlayerNames {
public:
    EEPlayer() = delete;
    ~EEPlayer() = delete;
    void SetGameResult(long inState);

    EeRtsUnitBucket mUnitBuckets[128] = {};
    EECivilization mCivilization;
    EEPlayerStatistics mSavedGroups;
    EeUnitsPlayerEventList mEvents;
};
typedef EEPlayer RTSPlayer;
#endif
