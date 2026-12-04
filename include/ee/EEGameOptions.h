// EEGameOptions.h
#ifndef EE_EEGAMEOPTIONS_H
#define EE_EEGAMEOPTIONS_H
#include "rust/sim/records.h"

class TSReadWriteLock;

static const unsigned long kLoadTypeCount = 6;

class EEGameOptionsPlayer : public EeAppOptionsPlayerFields {
public:
    EEGameOptionsPlayer();
    EEGameOptionsPlayer& operator=(const EEGameOptionsPlayer& inOther)   // 0x12f526 (every member)
    {
        static_cast<EeAppOptionsPlayerFields&>(*this) = inOther;
        this->mName = inOther.mName;
        return *this;
    }

    UWideString mName;                      // +0x08 in the original
};

class EEGameOptions : public EeAppOptionsFields {
public:
    EEGameOptions();
    EEGameOptions(const EEGameOptions& inOther);
    ~EEGameOptions();                       // 0x12f892 (out of line: the lobby's GameType calls it)
    EEGameOptions& operator=(const EEGameOptions& inOther);

    EEGameOptionsPlayer mPlayers[16];       // +0x000
    UWideString mCampaignName;              // +0x380
    UWideString mScenarioName;              // +0x394
    UWideString mMapType;                   // +0x3a8 option 2 (the map script name; also the file the lobby loads)
    UWideString mMapName;                   // +0x3bc
    TSReadWriteLock* mLock;                 // +0x3d0
};
#endif
