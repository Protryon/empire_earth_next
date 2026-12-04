// EEGameOptions.h
#ifndef EE_EEGAMEOPTIONS_H
#define EE_EEGAMEOPTIONS_H
#include "rust/sim/records.h"
class TSReadWriteLock;

class EEGameOptionsPlayer : public EeAppOptionsPlayerFields {
public:
    EEGameOptionsPlayer();
    UWideString mName;
};

class EEGameOptions : public EeAppOptionsFields {
public:
    EEGameOptions();
    ~EEGameOptions();

    EEGameOptionsPlayer mPlayers[16];
    UWideString mCampaignName, mScenarioName, mMapType, mMapName;
    TSReadWriteLock* mLock;
};
#endif
