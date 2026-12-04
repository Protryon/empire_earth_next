// EEAmbientSoundManager.h
#ifndef EE_EEAMBIENTSOUNDMANAGER_H
#define EE_EEAMBIENTSOUNDMANAGER_H
#include "rust/game/records.h"
#include "rust/game/app.h"

class EEAmbientWorldAnalyzer : public EeAppAmbientCounts {
public:
    EEAmbientWorldAnalyzer() { ee_app_ambient_clear(this); this->mForestType = 0; }
};
class EEAmbientSoundManager : public EeAppAmbientFields {
public:
    EEAmbientSoundManager();                // 0x124ee2 (Empire Earth.cpp's chain; stores EEAmbientWorldAnalyzer's vtable)
    ~EEAmbientSoundManager();

    EEAmbientWorldAnalyzer mAnalyzer;       // +0x04 (the ctor stored its vtable)
    URandom mRandom;                        // +0x34 (seed 1)
    void* mSounds[3] = {};                  // +0x44 the sounds (was std::vector<EEAmbientSound>, 0x4c-byte entries): a Rust
};

extern EEAmbientSoundManager gAmbientSoundManager;
#endif
