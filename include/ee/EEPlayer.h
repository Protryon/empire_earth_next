// EEPlayer.h: EEPlayer view (fields in Rust records).
#ifndef EE_EEPLAYER_H
#define EE_EEPLAYER_H
#include "ee/EECivilization.h"
#include "rust/sim/records.h"

class EEPlayer;
class EEUnit;
typedef EEUnit RTSUnit;

class EEGroup : public EeUnitsGroup {
public:
    EEGroup() = delete;
    ~EEGroup() = delete;
};

extern "C" int32_t ee_gamecpp_tech_host(void* tree, int32_t op, EeTechHostIo* io);

class EEPlayer : public EeUnitsPlayerKind, public EeUnitsRtsPlayerFields, public EeUnitsPlayerSaved, public EeUnitsPlayerFields,
                 public EeUnitsPlayerObjects, public EeUnitsPlayerNames {
public:
    EEPlayer() = delete;
    ~EEPlayer() = delete;
    void SetGameResult(long inState);

    EeRtsUnitBucket mUnitBuckets[128] = {};
    EECivilization mCivilization;
    EeUnitsPlayerStatistics mSavedGroups;
    EeUnitsPlayerEventList mEvents;
};
typedef EEPlayer RTSPlayer;
#endif
