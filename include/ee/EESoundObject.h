// C:\EEX\Empire Earth\Database\EESoundObject.h (RECONSTRUCTION; file name inferred). One sound of
// db\dbsounds.dat (vtable 0x43f7c0; EESoundObject.cpp around 0xda600). Field names are provisional; offsets proven by
// the
// calamity units (sound playback). Requires ee/EEMedia.h.
#ifndef EE_EESOUNDOBJECT_H
#define EE_EESOUNDOBJECT_H

#include <stddef.h>
#include "rust/data/records.h"
#include "rust/game/records.h"
#include "rust/game/preload_media.h"
#include "ee/EEMedia.h"

class FSFile;
// 0x4e867c: the sound table (gSoundObjects; Rust's: ee_data db_tables.rs, filled by ee_game preload_media.rs)
extern "C" EeDbPtrTable ee_db_sounds;

// The record's members (mVolume, mMaxInstances, mCategory, mL24, mLooping) are EeDataSoundFields
// (rust/crates/ee_data tables.rs: the record and its copy), the second base; the use count (mMediaCount,
// mIsLoading) is EeDataMediaUse (media.rs), the third; mName and mSampleID are EeGameSoundMembers. Game core round 27: the
// object is a Rust allocation (ee_game preload_media.rs EeGameSound: its load, unload, play and destruction); this
// class is its view.
class EESoundObject : public EEMedia, public EeDataSoundFields, public EeDataMediaUse, public EeGameSoundMembers {
public:
    // the table of every sound by index (inline; its out-of-line COMDAT 0x525d sits in EEAUpgradeImprovement.cpp's
    // range after its first user; 0 past the end) (provisional name)
    static EESoundObject* Get(unsigned long inIndex) { return inIndex < ee_db_sounds.mSize ? (EESoundObject*)ee_db_sounds.mData[inIndex] : NULL; }
    // inline accessors: the calamity classes pass their values from registers and FP temporaries
    // the unit EESoundObject.cpp (0xda56d..0xda984; ??_G 0xda638, dtor 0xda654: preload_media.rs sound_delete)
    EESoundObject() = delete;   // made by the load (Rust)
    // EEMedia +0x04 0xda7e6 (counts a use; 9: no such sample)
    long LoadMedia() { return ee_preload_sound_load_media(this); }
    // EEMedia +0x08 0xda92e
    long UnloadMedia() { return ee_preload_sound_unload_media(this); }
    // 0xda680 (db\dbsounds.dat)
    static long LoadTable(FSFile* inFile) { return ee_preload_load_sounds(inFile); }
    bool GetLooping() const { return this->mLooping; }
    unsigned long GetSampleID() const { return this->mSampleID; }
    float GetVolume() const { return this->mVolume; }
    // 0xb62d3 (ICF-folded with EEContagionHelper::SetFunctor: the store to +0x14; the debug sound panel 0x2545c0) (provisional name)
    void SetVolume(float inVolume) { this->mVolume = inVolume; }
    // 0xda891: plays it at (1, 0, 1) through 0xda8a9 (provisional name)
    void Play() { this->Play(1.0f, 0.0f, 1.0f); }
    // 0xda8a9 (EEUGUnloadTransport::Unload) (provisional name)
    long Play(float inVolume, float inPan, float inPitch) { return ee_preload_play_sound(this, inVolume, inPan, inPitch); }
};
static_assert(sizeof(EESoundObject) == sizeof(EeGameSound) && offsetof(EESoundObject, mName) == offsetof(EeGameSound, members),
              "EESoundObject is a view of preload_media.rs EeGameSound");

// dbsounds' sounds by table index (EESoundID): Rust's enum (ee_sim game_ids.rs), emitted back as a plain C++ enum with its evidence comments.

#endif
