// EEMusicManager.h
#ifndef EE_EEMUSICMANAGER_H
#define EE_EEMUSICMANAGER_H
#include "rust/game/records.h"
class EEMusicObject;
class SEConductor;
class TSEvent;
class TSThread;

class EEMusicManager {
public:
    EEMusicManager(SEConductor* inConductor, long inThreadPriority);
    ~EEMusicManager();

    void SetIntensity(unsigned long inIntensity);   // 0x131f87 (then mSetIntensity->Set())
    void Start() { this->mStart->Set(); }
    void Stop() { this->mStop->Set(); }

    URandom mRandom;                        // +0x04 (seeded with TMGetTime())
    SEConductor* mConductor;                // +0x14
    TSThread* mThread;                      // +0x18
    TSEvent* mThreadCreated;                // +0x1c (the ctor's CreateEvent asserts name the events)
    TSEvent* mThreadDone;                   // +0x20
    TSEvent* mExit;                         // +0x24
    TSEvent* mPause;                        // +0x28
    TSEvent* mSetIntensity;                 // +0x2c
    TSEvent* mStart;                        // +0x30
    TSEvent* mStop;                         // +0x34
    EEMusicObject* mMusic;                  // +0x38 the song playing
    long mScoreID;                          // +0x3c its conductor score
    long mState;                            // +0x40 0 stopped, 1 paused, 2 playing
    unsigned long mIntensityDelay;          // +0x44 (5000 ms before an intensity may drop)
    unsigned long mIntensity;               // +0x48
    volatile unsigned long mTimeToNextSong; // +0x4c (the wait's timeout; 600000 at first; volatile: Update re-reads it)
    unsigned long mRequestedIntensity;      // +0x50
};

extern EEMusicManager* gMusicManager;
#endif
