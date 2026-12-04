// Sound Engine (SESMInstanceNode, SEConductor, SEMixer, SESoundManager): whole in Rust (ee_audio).
#ifndef LLE_SESOUNDMANAGER_H
#define LLE_SESOUNDMANAGER_H
#include "rust/base/lle_enums.h"
#include "rust/audio/sound.h"
#include "rust/audio/mixer.h"
#include "lle/LLEForward.h"
class LLE_API SESMInstanceNode : URustView {
public:
    void Reference() { ee_sound_node_reference(Rec()); }
    void Dereference() { ee_sound_node_dereference(Rec()); }
    EeSoundNode* Rec() { return reinterpret_cast<EeSoundNode*>(this); }
};
class LLE_API SEConductor : URustView {
public:
    long LoadScore(const UWideString& inName, long& outID)
    {
        int32_t theID = (int32_t)outID;
        long theResult = ee_sound_conductor_load_score(Rust(), (const char*)inName, &theID);
        outID = theID;
        return theResult;
    }
    long SetIntensity(unsigned long inIntensity, bool inImmediate) { return ee_sound_conductor_set_intensity(Rust(), (uint32_t)inIntensity, inImmediate); }
    long SetVolume(float inVolume) { return ee_sound_conductor_set_volume(Rust(), inVolume); }
    const EeSoundConductor* Rust() const { return reinterpret_cast<const EeSoundConductor*>(this); }
};
class LLE_API SEMixer : URustView {
public:
    SEConductor& GetConductor() { return *reinterpret_cast<SEConductor*>(ee_sound_mixer_conductor(Rust())); }
    EeSoundMixer* Rust() const { return reinterpret_cast<EeSoundMixer*>(const_cast<SEMixer*>(this)); }
};
inline unsigned long EeSoundWide(uint32_t inValue)
{
    return inValue >= 0xfffffffeu ? (unsigned long)(long)(int32_t)inValue : (unsigned long)inValue;
}
class LLE_API SESoundManager : URustView {
public:
    unsigned long GetSampleID(SESMInstanceNode* inNode) { return EeSoundWide(ee_sound_manager_node_sample_id(Rust(), Node(inNode))); }
    static void InitializeSoundsPool(unsigned long, unsigned long, unsigned long) {}
    unsigned long Play(unsigned long inSampleID, float inVolume, float inPan, float inPitch, bool inLooping, char*)
        { return EeSoundWide(ee_sound_manager_play(Rust(), (uint32_t)inSampleID, inVolume, inPan, inPitch, inLooping)); }
    long Stop(SESMInstanceNode* inNode, bool inImmediately) { return ee_sound_manager_stop_node(Rust(), Node(inNode), inImmediately); }
    EeSoundManager* Rust() { return reinterpret_cast<EeSoundManager*>(this); }
    static EeSoundNode* Node(SESMInstanceNode* inNode) { return reinterpret_cast<EeSoundNode*>(inNode); }
};
#endif
