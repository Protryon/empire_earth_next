// EEGameOptions.h
#ifndef EE_EEGAMEOPTIONS_H
#define EE_EEGAMEOPTIONS_H
#include "rust/sim/records.h"
class TSReadWriteLock;

class EEGameOptionsPlayer : public EeAppOptionsPlayerFields {
public:
    EEGameOptionsPlayer() = delete;
    UWideString mName;
};

class EEGameOptions : public EeAppOptionsFields {
public:
    EEGameOptions() = delete;
    ~EEGameOptions() = delete;

    EEGameOptionsPlayer mPlayers[16];
    UWideString mCampaignName, mScenarioName, mMapType, mMapName;
    TSReadWriteLock* mLock;
};
#endif
