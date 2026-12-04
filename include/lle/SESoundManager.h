#ifndef LLE_SESOUNDMANAGER_H
#define LLE_SESOUNDMANAGER_H
#include "rust/base/lle_enums.h"
#include "rust/audio/sound.h"
#include "rust/audio/mixer.h"
#include "lle/LLEForward.h"
class LLE_API SESMInstanceNode : URustView {
public:
    void Reference() { ee_sound_node_reference(reinterpret_cast<EeSoundNode*>(this)); }
    void Dereference() { ee_sound_node_dereference(reinterpret_cast<EeSoundNode*>(this)); }
};
class LLE_API SEConductor : URustView {
public:
    long LoadScore(const UWideString& n, long& id) { int32_t i = (int32_t)id; long r = ee_sound_conductor_load_score(Rust(), (const char*)n, &i); id = i; return r; }
    long SetIntensity(unsigned long i, bool im) { return ee_sound_conductor_set_intensity(Rust(), (uint32_t)i, im); }
    long SetVolume(float v) { return ee_sound_conductor_set_volume(Rust(), v); }
    const EeSoundConductor* Rust() const { return reinterpret_cast<const EeSoundConductor*>(this); }
};
class LLE_API SEMixer : URustView {
public:
    SEConductor& GetConductor() { return *reinterpret_cast<SEConductor*>(ee_sound_mixer_conductor(reinterpret_cast<EeSoundMixer*>(this))); }
};
inline unsigned long EeSoundWide(uint32_t v) { return v >= 0xfffffffeu ? (unsigned long)(long)(int32_t)v : (unsigned long)v; }
class LLE_API SESoundManager : URustView {
public:
    unsigned long GetSampleID(SESMInstanceNode* n) { return EeSoundWide(ee_sound_manager_node_sample_id(Rust(), reinterpret_cast<EeSoundNode*>(n))); }
    static void InitializeSoundsPool(unsigned long, unsigned long, unsigned long) {}
    unsigned long Play(unsigned long id, float v, float p, float pt, bool lp, char*) { return EeSoundWide(ee_sound_manager_play(Rust(), (uint32_t)id, v, p, pt, lp)); }
    long Stop(SESMInstanceNode* n, bool im) { return ee_sound_manager_stop_node(Rust(), reinterpret_cast<EeSoundNode*>(n), im); }
    EeSoundManager* Rust() { return reinterpret_cast<EeSoundManager*>(this); }
};
#endif
