// EESoundObject.h
#ifndef EE_EESOUNDOBJECT_H
#define EE_EESOUNDOBJECT_H
#include <stddef.h>
#include "rust/data/records.h"
#include "rust/game/records.h"
#include "rust/game/preload_media.h"
#include "ee/EEMedia.h"

extern "C" EeDbPtrTable ee_db_sounds;

class EESoundObject : public EEMedia, public EeDataSoundFields, public EeDataMediaUse, public EeGameSoundMembers {
public:
    static EESoundObject* Get(unsigned long inIndex) { return inIndex < ee_db_sounds.mSize ? (EESoundObject*)ee_db_sounds.mData[inIndex] : NULL; }
    EESoundObject() = delete;   // made by the load (Rust)
    long LoadMedia() { return ee_preload_sound_load_media(this); }
    long UnloadMedia() { return ee_preload_sound_unload_media(this); }
    bool GetLooping() const { return this->mLooping; }
    unsigned long GetSampleID() const { return this->mSampleID; }
    float GetVolume() const { return this->mVolume; }
    void SetVolume(float inVolume) { this->mVolume = inVolume; }
    void Play() { this->Play(1.0f, 0.0f, 1.0f); }
    long Play(float inVolume, float inPan, float inPitch) { return ee_preload_play_sound(this, inVolume, inPan, inPitch); }
};
static_assert(sizeof(EESoundObject) == sizeof(EeGameSound) && offsetof(EESoundObject, mName) == offsetof(EeGameSound, members),
              "EESoundObject is a view of preload_media.rs EeGameSound");
#endif
