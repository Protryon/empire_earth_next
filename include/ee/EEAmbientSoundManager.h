// C:\EEX\Empire Earth\Empire Earth\EEAmbientSoundManager.h (RECONSTRUCTION; file name inferred). The ambient sounds
// (EEAmbientSoundManager.cpp 0x124ee2..0x1273d7; the ctor 0x124ee2 runs from Empire Earth's init chain 0x13ee5a). The
// game's instance is gAmbientSoundManager (0x52f5d0). Only what the
// game settings events need.
#ifndef EE_EEAMBIENTSOUNDMANAGER_H
#define EE_EEAMBIENTSOUNDMANAGER_H

#include "rust/game/records.h"
#include "rust/game/app.h"

class FSFile;

class EEUnit;
class EEComplexUnit;
// the ambient sounds' world analyzer (+0x04 of the manager; its vtable is stored by the manager's ctor) (provisional
// name)
// name from that vtable's RTTI
// The counts are EeAppAmbientCounts (rust/ee_app.h; ee_app ambient.rs: mNumAirRaiders, mNumTrees, mNumCitizens,
// mNumAttackers, mNumFarms, mNumGoats, mNumEagles, mL20, mL24, mL28, mForestType (the first forest's +0x68)), the base.
class EEAmbientWorldAnalyzer : public EeAppAmbientCounts {
public:
    EEAmbientWorldAnalyzer() { ee_app_ambient_clear(this); this->mForestType = 0; }
    // (??_G 0x12735f, an EEAmbientSoundManager.cpp COMDAT; port: no vtable, the counts at 0)
};
// The manager's plain members are EeAppAmbientFields (ee_app ambient.rs: mState 1..4, mFrameCount, mNextUpdateFrame,
// mUpdateInterval (10), mIsEnabled, mIsPaused), the base; every decision is Rust over EEAmbientSoundManager.cpp's host.
class EEAmbientSoundManager : public EeAppAmbientFields {
public:
    EEAmbientSoundManager();                // 0x124ee2 (Empire Earth.cpp's chain; stores EEAmbientWorldAnalyzer's vtable)
    // port: not virtual (no class derives from it): the record at 0, the analyzer's counts next (ee_game gamecpp
    // ambient_io.rs EeGamecppAmbientHead)
    ~EEAmbientSoundManager();
    // (SetEnabled 0x12572e, StopSounds 0x1257bc, Restart 0x125800, Pause 0x1252b4, the inline IsUpdateDue (COMDAT
    // 0x111709) and Update 0x125685, EERenderObject::FillRenderLists's per-frame calls: Rust's, ee_game gamecpp
    // ambient_io.rs game_set_enabled, game_stop_sounds, game_restart, game_pause, game_count_frame, game_update)
    // (Load 0x125012, the 0x98-byte sound records: ee_game gamecpp ambient_io.rs ee_gamecpp_ambient_load; ClearSounds:
    // ee_gamecpp_ambient_clear)
    float Random() { return this->mRandom.Generate(); }   // inline (COMDAT 0x12737c)

    EEAmbientWorldAnalyzer mAnalyzer;       // +0x04 (the ctor stored its vtable)
    URandom mRandom;                        // +0x34 (seed 1)
    void* mSounds[3] = {};                  // +0x44 the sounds (was std::vector<EEAmbientSound>, 0x4c-byte entries): a Rust
                                            // vector's pointer, length and capacity (gamecpp ambient_io.rs SoundM)
};

extern EEAmbientSoundManager gAmbientSoundManager;

#endif
