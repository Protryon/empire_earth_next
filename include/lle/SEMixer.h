// C:\EEX\Low-Level Engine\Sound Engine\SEMixer.h (RECONSTRUCTION). Whole in Rust (ee_audio mixerobj/conductorobj).
#ifndef LLE_SEMIXER_H
#define LLE_SEMIXER_H

#include "rust/base/lle_enums.h"
#include "rust/audio/sound.h"
#include "rust/audio/mixer.h"
#include "lle/LLEForward.h"

class LLE_API SEConductor : URustView {
public:
    long LoadScore(const UWideString& inName, long& outID)
    {
        int32_t theID = (int32_t)outID;
        long theResult = ee_sound_conductor_load_score(Rust(), (const char*)inName, &theID);
        outID = theID;
        return theResult;
    }
    long SetChannelGroupCount(unsigned long inCount) { return ee_sound_conductor_set_channel_group_count(Rust(), (uint32_t)inCount); }
    long SetConductorState(unsigned long inState) { return ee_sound_conductor_set_state(Rust(), (uint32_t)inState); }
    long SetIntensity(unsigned long inIntensity, bool inImmediate) { return ee_sound_conductor_set_intensity(Rust(), (uint32_t)inIntensity, inImmediate); }
    long SetMusicFolder(const UWideString& inFolder) { return ee_sound_conductor_set_music_folder(Rust(), (const char*)inFolder); }
    long SetReverb(unsigned long inReverb) { return ee_sound_conductor_set_reverb(Rust(), (uint32_t)inReverb); }
    long SetVolume(float inVolume) { return ee_sound_conductor_set_volume(Rust(), inVolume); }
    long UnloadScore(long inID) { return ee_sound_conductor_unload_score(Rust(), (int32_t)inID); }
    const EeSoundConductor* Rust() const { return reinterpret_cast<const EeSoundConductor*>(this); }
};

class LLE_API SEMixer : URustView {
public:
    SEConductor& GetConductor() { return *reinterpret_cast<SEConductor*>(ee_sound_mixer_conductor(Rust())); }
    EeSoundMixer* Rust() const { return reinterpret_cast<EeSoundMixer*>(const_cast<SEMixer*>(this)); }
};

#endif
