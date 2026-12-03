// C:\EEX\Empire Earth\Empire Earth\EEAmbientSound.h (RECONSTRUCTION; file name inferred).
// One ambient sound's database record (the sound itself, vtable 0x441df8, sizeof 0x4c, is Rust's: ee_game gamecpp
// ambient_io.rs). Members by Init's copy of the 0x98-byte record (provisional names).
#ifndef EE_EEAMBIENTSOUND_H
#define EE_EEAMBIENTSOUND_H

#include <stdint.h>   // int32_t/uint32_t: the on-disk fields' fixed widths

// the 0x98-byte record Init copies from (EEAmbientSoundManager::Load reads them from the file)
struct EEAmbientSoundRecord {
    char mLabel[100];                       // +0x000 the row name (the game never reads it; the text's label)
    int32_t mUnusedDatabaseID;              // +0x064 the database row id (not read)
    int32_t mIndex;                         // +0x68 (the slot; < 0: unused)
    int32_t mSoundID;                       // +0x6c
    float mMaximumVolume;                   // +0x70
    float mStartVolume;                     // +0x74
    float mFadeUp;                          // +0x78 (Init copies it to +0x28 with a plain mov)
    float mFadeDown;                        // +0x7c (to +0x2c)
    float mProbability;                     // +0x80
    unsigned char _u84[0xc];                // +0x84
    int32_t mIntervalSeconds;               // +0x90
    unsigned char _u94[0x4];                // +0x94
};
static_assert(sizeof(EEAmbientSoundRecord) == 152, "on-disk record: 152 bytes on every target");

// (the ambient sound itself, EEAmbientSound: ee_game gamecpp ambient_io.rs SoundM since game core round 25)

#endif
